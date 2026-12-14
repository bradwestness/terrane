//! SMT-LIB2 expression, call-contract, and operator encoding.

use crate::vcgen::{SymState, VcContext};
use std::collections::BTreeMap;
use terrane_ir::{BinOp, Expr, Span, Type, UnOp, format_expr};

impl VcContext<'_> {
    pub(crate) fn encode_expr(
        &mut self,
        expr: &Expr,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        match expr {
            Expr::Int(v) => format_int(*v),
            Expr::Int32(v) => format_int(i64::from(*v)),
            Expr::Float(v) => format!("{v:.6}"),
            Expr::Bool(b) => b.to_string(),
            Expr::Unit => "0".to_owned(),
            Expr::Str(s) => {
                let sym = self.fresh("str_bytes", "Int");
                state.buf_lens.insert(sym.clone(), s.len().to_string());
                sym
            }
            Expr::Var(name) => state
                .env
                .get(name)
                .cloned()
                .unwrap_or_else(|| format!("u_{}", sanitize_ident(name))),
            Expr::Hole(name) => self.fresh(&format!("hole_{}", sanitize_ident(name)), "Int"),
            Expr::Unary { op, arg } => {
                let a = self.encode_expr(arg, state, span, emit_checks);
                match op {
                    UnOp::Not => format!("(not {a})"),
                    UnOp::Neg => format!("(- {a})"),
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let l = self.encode_expr(lhs, state, span, emit_checks);
                let r = self.encode_expr(rhs, state, span, emit_checks);
                if emit_checks && matches!(op, BinOp::Div | BinOp::Rem) {
                    self.emit_obligation(
                        "div_non_zero",
                        format!("divisor non-zero for {}", format_expr(expr)),
                        span,
                        state,
                        &format!("(not (= {r} 0))"),
                    );
                }
                encode_binop(*op, &l, &r)
            }
            Expr::Select {
                cond,
                then_val,
                else_val,
            } => {
                let c = self.encode_expr(cond, state, span, emit_checks);
                let t = self.encode_expr(then_val, state, span, emit_checks);
                let e = self.encode_expr(else_val, state, span, emit_checks);
                format!("(ite {c} {t} {e})")
            }
            Expr::Call { callee, args } => self.encode_call(callee, args, state, span, emit_checks),
            Expr::Host { args, .. } => {
                for a in args {
                    let _ = self.encode_expr(a, state, span, emit_checks);
                }
                self.fresh("host_ret", "Int")
            }
            Expr::Alloc { count } | Expr::AllocBytes { count } => {
                let n = self.encode_expr(count, state, span, emit_checks);
                if emit_checks {
                    self.emit_obligation(
                        "alloc_non_negative",
                        format!("alloc count >= 0 for {}", format_expr(count)),
                        span,
                        state,
                        &format!("(>= {n} 0)"),
                    );
                }
                let buf_sym = self.fresh("buf", "Int");
                state.buf_lens.insert(buf_sym.clone(), n);
                buf_sym
            }
            Expr::Load { buf, index } => {
                let b = self.encode_expr(buf, state, span, emit_checks);
                let i = self.encode_expr(index, state, span, emit_checks);
                if emit_checks {
                    self.emit_buf_bounds_check(&b, &i, span, state, "load");
                }
                self.fresh("elem", "Int")
            }
            Expr::LoadU8 { buf, index } => {
                let b = self.encode_expr(buf, state, span, emit_checks);
                let i = self.encode_expr(index, state, span, emit_checks);
                if emit_checks {
                    self.emit_buf_bounds_check(&b, &i, span, state, "load_u8");
                }
                let byte_sym = self.fresh("byte", "Int");
                state
                    .assumptions
                    .push(format!("(and (>= {byte_sym} 0) (<= {byte_sym} 255))"));
                byte_sym
            }
            Expr::BufLen { buf } => {
                let b = self.encode_expr(buf, state, span, emit_checks);
                state
                    .buf_lens
                    .get(&b)
                    .cloned()
                    .unwrap_or_else(|| self.fresh("buf_len", "Int"))
            }
        }
    }

    fn encode_call(
        &mut self,
        callee: &str,
        args: &[Expr],
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let arg_smts: Vec<String> = args
            .iter()
            .map(|a| self.encode_expr(a, state, span, emit_checks))
            .collect();

        let ret_sort = self.fns.get(callee).map_or("Int", |f| smt_sort(f.ret));
        let ret_sym = self.fresh(&format!("call_{}", sanitize_ident(callee)), ret_sort);

        if let Some(callee_fn) = self.fns.get(callee) {
            let mut sub_state = SymState {
                env: BTreeMap::new(),
                buf_lens: state.buf_lens.clone(),
                assumptions: state.assumptions.clone(),
            };
            for (p, arg_smt) in callee_fn.params.iter().zip(arg_smts.iter()) {
                sub_state.env.insert(p.name.clone(), arg_smt.clone());
            }

            if emit_checks {
                for req in &callee_fn.requires {
                    let req_smt = self.encode_expr(req, &mut sub_state, span, false);
                    self.emit_obligation(
                        "precondition",
                        format!("call {callee} requires {}", format_expr(req)),
                        span,
                        state,
                        &req_smt,
                    );
                }
            }

            sub_state.env.insert("result".to_owned(), ret_sym.clone());
            for ens in &callee_fn.ensures {
                let ens_smt = self.encode_expr(ens, &mut sub_state, span, false);
                state.assumptions.push(ens_smt);
            }
        }
        ret_sym
    }
}

fn encode_binop(op: BinOp, l: &str, r: &str) -> String {
    match op {
        BinOp::Add => format!("(+ {l} {r})"),
        BinOp::Sub => format!("(- {l} {r})"),
        BinOp::Mul => format!("(* {l} {r})"),
        BinOp::Div => format!("(div {l} {r})"),
        BinOp::Rem => format!("(mod {l} {r})"),
        BinOp::Band => format!("(s64_of_bv (bvand ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::Bor => format!("(s64_of_bv (bvor ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::Bxor => format!("(s64_of_bv (bvxor ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::Shl => format!("(s64_of_bv (bvshl ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::Shr => format!("(s64_of_bv (bvashr ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::ShrU => format!("(s64_of_bv (bvlshr ((_ int2bv 64) {l}) ((_ int2bv 64) {r})))"),
        BinOp::Eq => format!("(= {l} {r})"),
        BinOp::Ne => format!("(not (= {l} {r}))"),
        BinOp::Lt => format!("(< {l} {r})"),
        BinOp::Le => format!("(<= {l} {r})"),
        BinOp::Gt => format!("(> {l} {r})"),
        BinOp::Ge => format!("(>= {l} {r})"),
        BinOp::And => format!("(and {l} {r})"),
        BinOp::Or => format!("(or {l} {r})"),
        BinOp::Implies => format!("(=> {l} {r})"),
    }
}

pub(crate) const fn smt_sort(ty: Type) -> &'static str {
    match ty {
        Type::Bool => "Bool",
        Type::F64 => "Real",
        Type::I32 | Type::I64 | Type::Unit | Type::Buf | Type::Bytes => "Int",
    }
}

fn format_int(v: i64) -> String {
    if v < 0 {
        format!("(- {})", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

pub(crate) fn sanitize_ident(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{ObligationStatus, Z3Config, prove_module};
    use terrane_ir::parse_module;

    #[test]
    fn z3_proves_valid_clamp_add_contract() {
        let m = parse_module(
            "(module clamp
               (fn clamp_add
                 (params (val a i64) (val b i64) (val max i64))
                 (eff)
                 (req (and (ge a 0) (ge b 0) (gt max 0) (le a max) (le b max)))
                 (ens (and (ge result 0) (le result max)))
                 (ret i64)
                 (body
                   (let sum (add a b))
                   (if (gt sum max)
                     (then (ret max))
                     (else (ret sum))))))",
        )
        .expect("parse");

        let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
        assert!(report.all_proved, "expected proof, got: {report:?}");
        assert_eq!(report.proved, 2);
    }

    #[test]
    fn z3_returns_counterexample_for_buggy_postcondition() {
        let m = parse_module(
            "(module buggy
               (fn bad_abs
                 (params (val x i64))
                 (eff)
                 (ens (ge result 0))
                 (ret i64)
                 (body (ret x))))",
        )
        .expect("parse");

        let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
        assert!(!report.all_proved);
        assert_eq!(
            report.obligations[0].status,
            ObligationStatus::Counterexample
        );
        let ce = report.obligations[0]
            .counterexample
            .as_ref()
            .expect("counterexample model");
        let x_val: i64 = ce["x"].parse().expect("integer witness");
        assert!(x_val < 0);
    }

    #[test]
    fn z3_catches_unchecked_division_by_zero() {
        let m = parse_module(
            "(module div0
               (fn unsafe_div
                 (params (val a i64) (val b i64))
                 (eff)
                 (ret i64)
                 (body (ret (div a b)))))",
        )
        .expect("parse");

        let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
        assert!(!report.all_proved);
        assert_eq!(report.obligations[0].kind, "div_non_zero");
        let ce = report.obligations[0].counterexample.as_ref().expect("ce");
        assert_eq!(ce.get("b").map(String::as_str), Some("0"));
    }

    #[test]
    fn z3_preserves_branch_callee_postcondition_across_if_merge() {
        let m = parse_module(
            "(module branch_merge
               (fn bounded
                 (params (val x i64) (val limit i64))
                 (eff)
                 (req (ge limit 0))
                 (ens (and (ge result 0) (le result limit)))
                 (ret i64)
                 (body
                   (if (lt x 0) (then (ret 0)))
                   (if (gt x limit) (then (ret limit)))
                   (ret x)))
               (fn caller
                 (params (val flag bool) (val x i64) (val limit i64))
                 (eff)
                 (req (ge limit 0))
                 (ens (and (ge result 0) (le result limit)))
                 (ret i64)
                 (body
                   (let_mut v 0)
                   (if flag
                     (then (set v (call bounded x limit)))
                     (else (set v 0)))
                   (ret v))))",
        )
        .expect("parse");

        let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
        assert!(
            report.all_proved,
            "branch postcondition should survive merge_states: {report:#?}"
        );
    }
}
