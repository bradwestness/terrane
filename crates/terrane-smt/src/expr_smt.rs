//! SMT-LIB2 expression, call-contract, and operator encoding.

use crate::vcgen::{SymState, VcContext};
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{BinOp, ConstVal, Expr, Span, Stmt, Type, UnOp, format_expr};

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
            Expr::Var(name) => {
                if let Some(sym) = state.env.get(name) {
                    sym.clone()
                } else if let Some(c) = self.consts.get(name.as_str()) {
                    match &c.value {
                        ConstVal::I64(v) => format_int(*v),
                        ConstVal::I32(v) => format_int(i64::from(*v)),
                        ConstVal::F64(v) => format!("{v:.6}"),
                        ConstVal::Bool(b) => b.to_string(),
                        ConstVal::Bytes(s) => {
                            let sym = self.fresh("str_bytes", "Int");
                            state.buf_lens.insert(sym.clone(), s.len().to_string());
                            sym
                        }
                    }
                } else {
                    format!("u_{}", sanitize_ident(name))
                }
            }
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
            Expr::Host { op, args } => self.encode_host_op(*op, args, state, span, emit_checks),
            Expr::Alloc { count } | Expr::AllocBytes { count } => {
                self.encode_alloc(count, state, span, emit_checks)
            }
            Expr::Load { buf, index } => {
                self.encode_load(buf, index, false, state, span, emit_checks)
            }
            Expr::LoadU8 { buf, index } => {
                self.encode_load(buf, index, true, state, span, emit_checks)
            }
            Expr::BufLen { buf } => {
                let b = self.encode_expr(buf, state, span, emit_checks);
                self.buf_len_sym(&b, state)
            }
            Expr::NewStruct { name, args } => {
                self.encode_new_struct(name, args, state, span, emit_checks)
            }
            Expr::GetField { target, field } => {
                self.encode_get_field(target, field, state, span, emit_checks)
            }
            Expr::MakeEnum {
                enum_name,
                variant,
                args,
            } => self.encode_make_enum(enum_name, variant, args, state, span, emit_checks),
            Expr::IsVariant { target, variant } => {
                self.encode_is_variant(target, variant, state, span, emit_checks)
            }
            Expr::EnumTag { target } => self.encode_enum_tag(target, state, span, emit_checks),
            Expr::Race { lhs, rhs } => self.encode_race(lhs, rhs, state, span, emit_checks),
        }
    }

    fn encode_alloc(
        &mut self,
        count: &Expr,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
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

    fn encode_load(
        &mut self,
        buf: &Expr,
        index: &Expr,
        is_u8: bool,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let b = self.encode_expr(buf, state, span, emit_checks);
        let i = self.encode_expr(index, state, span, emit_checks);
        if emit_checks {
            let label = if is_u8 { "load_u8" } else { "load" };
            self.emit_buf_bounds_check(&b, &i, span, state, label);
        }
        if is_u8 {
            let byte_sym = self.fresh("byte", "Int");
            state
                .assumptions
                .push(format!("(and (>= {byte_sym} 0) (<= {byte_sym} 255))"));
            byte_sym
        } else {
            self.fresh("elem", "Int")
        }
    }

    fn encode_new_struct(
        &mut self,
        name: &str,
        args: &[Expr],
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let arg_smts: Vec<String> = args
            .iter()
            .map(|a| self.encode_expr(a, state, span, emit_checks))
            .collect();
        let sym = self.fresh(&format!("struct_{}", sanitize_ident(name)), "Int");
        if let Some(st) = self.structs.get(name) {
            for (field, val_smt) in st.fields.iter().zip(arg_smts) {
                state
                    .field_vals
                    .insert((sym.clone(), field.name.clone()), val_smt);
            }
        }
        sym
    }

    fn encode_get_field(
        &mut self,
        target: &Expr,
        field: &str,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let tgt = self.encode_expr(target, state, span, emit_checks);
        let key = (tgt.clone(), field.to_owned());
        if let Some(existing) = state.field_vals.get(&key) {
            return existing.clone();
        }
        let fld_sym = format!("fld_{}_{}", sanitize_ident(&tgt), sanitize_ident(field));
        let sort = self.infer_field_sort(field);
        self.declare_once(fld_sym.clone(), sort);
        state.field_vals.insert(key, fld_sym.clone());
        fld_sym
    }

    pub(crate) fn infer_field_sort(&self, field_name: &str) -> &'static str {
        for st in self.structs.values() {
            if let Some(f) = st.fields.iter().find(|f| f.name == field_name) {
                return smt_sort(&f.ty);
            }
        }
        "Int"
    }

    pub(crate) fn buf_len_sym(&mut self, buf_smt: &str, state: &mut SymState) -> String {
        if let Some(existing) = state.buf_lens.get(buf_smt) {
            return existing.clone();
        }
        let len_sym = format!("len_{}", sanitize_ident(buf_smt));
        self.declare_once(len_sym.clone(), "Int");
        state.assumptions.push(format!("(>= {len_sym} 0)"));
        state.buf_lens.insert(buf_smt.to_owned(), len_sym.clone());
        len_sym
    }

    pub(crate) fn walk_copy_bytes(
        &mut self,
        args: (&Expr, &Expr, &Expr, &Expr, &Expr),
        span: Span,
        state: &mut SymState,
    ) {
        let (dst, dst_off, src, src_off, count) = args;
        let dst_smt = self.encode_expr(dst, state, span, true);
        let dst_off_smt = self.encode_expr(dst_off, state, span, true);
        let src_smt = self.encode_expr(src, state, span, true);
        let src_off_smt = self.encode_expr(src_off, state, span, true);
        let cnt_smt = self.encode_expr(count, state, span, true);
        let d_len = self.buf_len_sym(&dst_smt, state);
        let s_len = self.buf_len_sym(&src_smt, state);
        self.emit_obligation(
            "copy_bytes_bounds",
            "copy_bytes count >= 0".to_owned(),
            span,
            state,
            &format!("(>= {cnt_smt} 0)"),
        );
        self.emit_obligation(
            "copy_bytes_bounds",
            "copy_bytes src range in bounds: 0 <= src_off && src_off + count <= len(src)"
                .to_owned(),
            span,
            state,
            &format!("(and (>= {src_off_smt} 0) (<= (+ {src_off_smt} {cnt_smt}) {s_len}))"),
        );
        self.emit_obligation(
            "copy_bytes_bounds",
            "copy_bytes dst range in bounds: 0 <= dst_off && dst_off + count <= len(dst)"
                .to_owned(),
            span,
            state,
            &format!("(and (>= {dst_off_smt} 0) (<= (+ {dst_off_smt} {cnt_smt}) {d_len}))"),
        );
    }

    pub(crate) fn merge_field_vals(
        &mut self,
        base: &mut SymState,
        cond_smt: &str,
        then_state: &SymState,
        else_state: &SymState,
    ) {
        let mut keys: Vec<(String, String)> = then_state
            .field_vals
            .keys()
            .chain(else_state.field_vals.keys())
            .cloned()
            .collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let t = then_state.field_vals.get(&key);
            let e = else_state.field_vals.get(&key);
            if let (Some(tv), Some(ev)) = (t, e)
                && tv != ev
            {
                let sort = self.infer_field_sort(&key.1);
                let merged = self.fresh(&format!("phi_fld_{}", sanitize_ident(&key.1)), sort);
                base.assumptions
                    .push(format!("(= {merged} (ite {cond_smt} {tv} {ev}))"));
                base.field_vals.insert(key, merged);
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

        let ret_sort = self.fns.get(callee).map_or("Int", |f| smt_sort(&f.ret));
        let ret_sym = self.fresh(&format!("call_{}", sanitize_ident(callee)), ret_sort);

        if let Some(callee_fn) = self.fns.get(callee) {
            let mut sub_state = SymState {
                env: BTreeMap::new(),
                var_types: BTreeMap::new(),
                buf_lens: state.buf_lens.clone(),
                field_vals: state.field_vals.clone(),
                enum_tags: state.enum_tags.clone(),
                enum_payloads: state.enum_payloads.clone(),
                assumptions: state.assumptions.clone(),
            };
            for (p, arg_smt) in callee_fn.params.iter().zip(arg_smts.iter()) {
                sub_state.env.insert(p.name.clone(), arg_smt.clone());
                sub_state.var_types.insert(p.name.clone(), p.ty.clone());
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
            sub_state
                .var_types
                .insert("result".to_owned(), callee_fn.ret.clone());
            if matches!(callee_fn.ret, Type::Buf | Type::Bytes) {
                let _ = self.buf_len_sym(&ret_sym, &mut sub_state);
            }
            self.init_enum_param(&ret_sym, &ret_sym, &callee_fn.ret, &mut sub_state);
            for ens in &callee_fn.ensures {
                let ens_smt = self.encode_expr(ens, &mut sub_state, span, false);
                state.assumptions.push(ens_smt);
            }
            for (k, v) in sub_state.buf_lens {
                state.buf_lens.entry(k).or_insert(v);
            }
            for (k, v) in sub_state.enum_tags {
                state.enum_tags.entry(k).or_insert(v);
            }
            for (k, v) in sub_state.enum_payloads {
                state.enum_payloads.entry(k).or_insert(v);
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

pub(crate) const fn smt_sort(ty: &Type) -> &'static str {
    match ty {
        Type::Bool => "Bool",
        Type::F64 => "Real",
        Type::I32 | Type::I64 | Type::Unit | Type::Buf | Type::Bytes | Type::Named(_) => "Int",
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

pub(crate) fn collect_mutated_vars(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Set { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_mutated_vars(then_branch, out);
                collect_mutated_vars(else_branch, out);
            }
            Stmt::While { body, .. } | Stmt::Scope { body, .. } => collect_mutated_vars(body, out),
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_mutated_vars(&arm.body, out);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn collect_mutated_fields(stmts: &[Stmt], out: &mut BTreeSet<(String, String)>) {
    for stmt in stmts {
        match stmt {
            Stmt::SetField {
                target: Expr::Var(v),
                field,
                ..
            } => {
                out.insert((v.clone(), field.clone()));
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_mutated_fields(then_branch, out);
                collect_mutated_fields(else_branch, out);
            }
            Stmt::While { body, .. } | Stmt::Scope { body, .. } => {
                collect_mutated_fields(body, out);
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_mutated_fields(&arm.body, out);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn contains_break(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        Stmt::Break { .. } => true,
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => contains_break(then_branch) || contains_break(else_branch),
        Stmt::Match { arms, .. } => arms.iter().any(|a| contains_break(&a.body)),
        Stmt::Scope { body, .. } => contains_break(body),
        _ => false,
    })
}
