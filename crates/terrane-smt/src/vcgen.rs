//! Symbolic path-sensitive verification-condition generator for Terrane functions & statements.

use crate::expr_smt::{
    collect_mutated_fields, collect_mutated_vars, contains_break, sanitize_ident, smt_sort,
};
use crate::solver::SmtQuery;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use terrane_ir::{
    ConstDef, EnumDef, Expr, Function, Module, Span, Stmt, StructDef, Type, format_expr,
};

/// Generates all SMT proof obligations for every function in `module`.
#[must_use]
pub fn generate_module_queries(module: &Module) -> Vec<SmtQuery> {
    generate_subset_queries(module, None)
}

/// Generates SMT proof obligations for functions in `module` (all functions when `targets` is
/// `None`, or only functions whose names appear in `targets` — using all other functions'
/// `req`/`ens` contracts as modular summaries).
#[must_use]
pub fn generate_subset_queries(
    module: &Module,
    targets: Option<&BTreeSet<String>>,
) -> Vec<SmtQuery> {
    let fns: BTreeMap<&str, &Function> = module
        .functions
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect();
    let structs: BTreeMap<&str, &StructDef> = module
        .structs
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect();
    let enums: BTreeMap<&str, &EnumDef> =
        module.enums.iter().map(|e| (e.name.as_str(), e)).collect();
    let consts: BTreeMap<&str, &ConstDef> =
        module.consts.iter().map(|c| (c.name.as_str(), c)).collect();
    let mut queries = Vec::new();
    for func in &module.functions {
        if let Some(filter) = targets
            && !filter.contains(&func.name)
        {
            continue;
        }
        let mut ctx = VcContext::new(func, &fns, &structs, &enums, &consts);
        ctx.verify_function(func);
        queries.extend(ctx.queries);
    }
    queries
}

#[derive(Clone)]
pub(crate) struct SymState {
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) var_types: BTreeMap<String, Type>,
    pub(crate) buf_lens: BTreeMap<String, String>,
    pub(crate) field_vals: BTreeMap<(String, String), String>,
    pub(crate) enum_tags: BTreeMap<String, String>,
    pub(crate) enum_payloads: BTreeMap<(String, usize, usize), String>,
    pub(crate) assumptions: Vec<String>,
}

pub(crate) struct VcContext<'a> {
    pub(crate) func: &'a Function,
    pub(crate) fns: &'a BTreeMap<&'a str, &'a Function>,
    pub(crate) structs: &'a BTreeMap<&'a str, &'a StructDef>,
    pub(crate) enums: &'a BTreeMap<&'a str, &'a EnumDef>,
    pub(crate) consts: &'a BTreeMap<&'a str, &'a ConstDef>,
    pub(crate) decls: Vec<(String, &'static str)>,
    pub(crate) declared: BTreeSet<String>,
    pub(crate) witness_symbols: Vec<(String, String)>,
    fresh_counter: usize,
    loop_invariants_stack: Vec<Vec<Expr>>,
    pub(crate) queries: Vec<SmtQuery>,
}

impl<'a> VcContext<'a> {
    fn new(
        func: &'a Function,
        fns: &'a BTreeMap<&'a str, &'a Function>,
        structs: &'a BTreeMap<&'a str, &'a StructDef>,
        enums: &'a BTreeMap<&'a str, &'a EnumDef>,
        consts: &'a BTreeMap<&'a str, &'a ConstDef>,
    ) -> Self {
        Self {
            func,
            fns,
            structs,
            enums,
            consts,
            decls: Vec::new(),
            declared: BTreeSet::new(),
            witness_symbols: Vec::new(),
            fresh_counter: 0,
            loop_invariants_stack: Vec::new(),
            queries: Vec::new(),
        }
    }

    pub(crate) fn declare_once(&mut self, sym: String, sort: &'static str) {
        if self.declared.insert(sym.clone()) {
            self.decls.push((sym, sort));
        }
    }

    pub(crate) fn fresh(&mut self, prefix: &str, sort: &'static str) -> String {
        self.fresh_counter += 1;
        let sym = format!("{prefix}_{}", self.fresh_counter);
        self.declare_once(sym.clone(), sort);
        sym
    }

    fn verify_function(&mut self, func: &Function) {
        let mut state = SymState {
            env: BTreeMap::new(),
            var_types: BTreeMap::new(),
            buf_lens: BTreeMap::new(),
            field_vals: BTreeMap::new(),
            enum_tags: BTreeMap::new(),
            enum_payloads: BTreeMap::new(),
            assumptions: Vec::new(),
        };

        for p in &func.params {
            let smt_name = format!("p_{}", sanitize_ident(&p.name));
            let sort = smt_sort(&p.ty);
            self.declare_once(smt_name.clone(), sort);
            self.witness_symbols
                .push((p.name.clone(), smt_name.clone()));
            state.env.insert(p.name.clone(), smt_name.clone());
            state.var_types.insert(p.name.clone(), p.ty.clone());
            if matches!(p.ty, Type::Buf | Type::Bytes) {
                let len_sym = format!("len_{}", sanitize_ident(&p.name));
                self.declare_once(len_sym.clone(), "Int");
                self.witness_symbols
                    .push((format!("len({})", p.name), len_sym.clone()));
                state.assumptions.push(format!("(>= {len_sym} 0)"));
                state.buf_lens.insert(smt_name.clone(), len_sym);
            }
            self.init_enum_param(&p.name, &smt_name, &p.ty, &mut state);
        }

        for req in &func.requires {
            let req_smt = self.encode_expr(req, &mut state, func.span, false);
            state.assumptions.push(req_smt);
        }

        let _ = self.walk_block(&func.body, &mut state);
    }

    pub(crate) fn emit_obligation(
        &mut self,
        kind: &str,
        desc: String,
        span: Span,
        state: &SymState,
        goal: &str,
    ) {
        let mut script = String::from(
            "(set-logic ALL)\n\
             (define-fun s64_of_bv ((b (_ BitVec 64))) Int \
             (ite (bvslt b (_ bv0 64)) (- (bv2int b) 18446744073709551616) (bv2int b)))\n",
        );
        for (sym, sort) in &self.decls {
            let _ = writeln!(script, "(declare-const {sym} {sort})");
        }
        for asm in &state.assumptions {
            let _ = writeln!(script, "(assert {asm})");
        }
        let _ = writeln!(script, "(assert (not {goal}))");
        script.push_str("(check-sat)\n");

        self.queries.push(SmtQuery {
            function: self.func.name.clone(),
            kind: kind.to_owned(),
            description: desc,
            span,
            script,
            witness_symbols: self.witness_symbols.clone(),
        });
    }

    pub(crate) fn emit_buf_bounds_check(
        &mut self,
        buf_smt: &str,
        idx_smt: &str,
        span: Span,
        state: &SymState,
        op: &str,
    ) {
        let len_smt = state
            .buf_lens
            .get(buf_smt)
            .cloned()
            .unwrap_or_else(|| "0".to_owned());
        let goal = format!("(and (>= {idx_smt} 0) (< {idx_smt} {len_smt}))");
        self.emit_obligation(
            "buf_bounds",
            format!("{op} index in bounds: 0 <= idx < len"),
            span,
            state,
            &goal,
        );
    }

    pub(crate) fn walk_block(&mut self, stmts: &[Stmt], state: &mut SymState) -> bool {
        for stmt in stmts {
            if self.walk_stmt(stmt, state) {
                return true;
            }
        }
        false
    }

    fn walk_stmt(&mut self, stmt: &Stmt, state: &mut SymState) -> bool {
        match stmt {
            Stmt::Let { name, value, span }
            | Stmt::LetMut { name, value, span }
            | Stmt::Set { name, value, span } => {
                let val_ty = self.infer_expr_type_smt(value, state);
                let smt_val = self.encode_expr(value, state, *span, true);
                state.env.insert(name.clone(), smt_val);
                if let Some(ty) = val_ty {
                    state.var_types.insert(name.clone(), ty);
                }
                false
            }
            Stmt::Store { .. }
            | Stmt::StoreU8 { .. }
            | Stmt::CopyBytes { .. }
            | Stmt::SetField { .. } => {
                self.walk_mem_stmt(stmt, state);
                false
            }
            Stmt::Break { span } => {
                self.emit_loop_jump_invariants("break", *span, state);
                true
            }
            Stmt::Continue { span } => {
                self.emit_loop_jump_invariants("continue", *span, state);
                true
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                span,
            } => self.walk_if(cond, then_branch, else_branch, *span, state),
            Stmt::Match {
                scrutinee,
                arms,
                span,
            } => self.walk_match(scrutinee, arms, *span, state),
            Stmt::While {
                invariants,
                cond,
                body,
                span,
            } => {
                self.verify_while(invariants, cond, body, *span, state);
                false
            }
            Stmt::Scope { body, .. } => self.walk_scope(body, state),
            Stmt::Join {
                lhs_name,
                lhs_expr,
                rhs_name,
                rhs_expr,
                span,
            } => {
                self.walk_join(lhs_name, lhs_expr, rhs_name, rhs_expr, *span, state);
                false
            }
            Stmt::Assert { pred, span } => {
                self.walk_assert(pred, *span, state);
                false
            }
            Stmt::Expr { expr, span } => {
                let _ = self.encode_expr(expr, state, *span, true);
                false
            }
            Stmt::Ret { value, span } => {
                self.walk_ret(value, *span, state);
                true
            }
        }
    }

    fn walk_mem_stmt(&mut self, stmt: &Stmt, state: &mut SymState) {
        match stmt {
            Stmt::Store {
                buf,
                index,
                value,
                span,
            } => self.walk_store(buf, index, value, *span, state, "store"),
            Stmt::StoreU8 {
                buf,
                index,
                value,
                span,
            } => self.walk_store(buf, index, value, *span, state, "store_u8"),
            Stmt::CopyBytes {
                dst,
                dst_off,
                src,
                src_off,
                count,
                span,
            } => self.walk_copy_bytes((dst, dst_off, src, src_off, count), *span, state),
            Stmt::SetField {
                target,
                field,
                value,
                span,
            } => {
                let tgt = self.encode_expr(target, state, *span, true);
                let val = self.encode_expr(value, state, *span, true);
                state.field_vals.insert((tgt, field.clone()), val);
            }
            _ => {}
        }
    }

    fn walk_assert(&mut self, pred: &Expr, span: Span, state: &mut SymState) {
        let p_smt = self.encode_expr(pred, state, span, false);
        self.emit_obligation(
            "assert",
            format!("assert {}", format_expr(pred)),
            span,
            state,
            &p_smt,
        );
        state.assumptions.push(p_smt);
    }

    fn walk_ret(&mut self, value: &Expr, span: Span, state: &mut SymState) {
        let ret_smt = self.encode_expr(value, state, span, true);
        let mut post_state = state.clone();
        post_state.env.insert("result".to_owned(), ret_smt);
        post_state
            .var_types
            .insert("result".to_owned(), self.func.ret.clone());
        for ens in &self.func.ensures {
            let ens_smt = self.encode_expr(ens, &mut post_state, span, false);
            self.emit_obligation(
                "postcondition",
                format!("ensures {}", format_expr(ens)),
                span,
                &post_state,
                &ens_smt,
            );
        }
    }

    fn walk_store(
        &mut self,
        buf: &Expr,
        index: &Expr,
        value: &Expr,
        span: Span,
        state: &mut SymState,
        op: &str,
    ) {
        let b_smt = self.encode_expr(buf, state, span, true);
        let i_smt = self.encode_expr(index, state, span, true);
        let _ = self.encode_expr(value, state, span, true);
        self.emit_buf_bounds_check(&b_smt, &i_smt, span, state, op);
    }

    fn emit_loop_jump_invariants(&mut self, kind: &str, span: Span, state: &mut SymState) {
        if let Some(invs) = self.loop_invariants_stack.last().cloned() {
            for inv in &invs {
                let inv_smt = self.encode_expr(inv, state, span, false);
                self.emit_obligation(
                    &format!("loop_invariant_{kind}"),
                    format!("loop invariant on {kind}: {}", format_expr(inv)),
                    span,
                    state,
                    &inv_smt,
                );
            }
        }
    }

    fn walk_if(
        &mut self,
        cond: &Expr,
        then_branch: &[Stmt],
        else_branch: &[Stmt],
        span: Span,
        state: &mut SymState,
    ) -> bool {
        let c_smt = self.encode_expr(cond, state, span, true);
        let mut then_state = state.clone();
        then_state.assumptions.push(c_smt.clone());
        let then_ret = self.walk_block(then_branch, &mut then_state);

        let mut else_state = state.clone();
        else_state.assumptions.push(format!("(not {c_smt})"));
        let else_ret = self.walk_block(else_branch, &mut else_state);

        match (then_ret, else_ret) {
            (true, true) => true,
            (true, false) => {
                *state = else_state;
                false
            }
            (false, true) => {
                *state = then_state;
                false
            }
            (false, false) => {
                self.merge_states(state, &c_smt, &then_state, &else_state);
                false
            }
        }
    }

    fn verify_while(
        &mut self,
        invariants: &[Expr],
        cond: &Expr,
        body: &[Stmt],
        span: Span,
        state: &mut SymState,
    ) {
        for inv in invariants {
            let inv_smt = self.encode_expr(inv, state, span, false);
            self.emit_obligation(
                "loop_invariant_entry",
                format!("loop invariant on entry: {}", format_expr(inv)),
                span,
                state,
                &inv_smt,
            );
        }

        let mut mutated = BTreeSet::new();
        collect_mutated_vars(body, &mut mutated);
        let mut havoc_state = state.clone();
        for var in &mutated {
            let var_ty = state.var_types.get(var).cloned();
            let sort = var_ty.as_ref().map_or("Int", smt_sort);
            let sym = self.fresh(&format!("loop_{}", sanitize_ident(var)), sort);
            havoc_state.env.insert(var.clone(), sym.clone());
            if let Some(ty) = var_ty {
                self.init_enum_param(var, &sym, &ty, &mut havoc_state);
            }
        }
        let mut mutated_fields = BTreeSet::new();
        collect_mutated_fields(body, &mut mutated_fields);
        for (var, field) in &mutated_fields {
            if let Some(tgt) = havoc_state.env.get(var).cloned() {
                let sym = self.fresh(&format!("loop_fld_{}", sanitize_ident(field)), "Int");
                havoc_state.field_vals.insert((tgt, field.clone()), sym);
            }
        }
        for inv in invariants {
            let inv_smt = self.encode_expr(inv, &mut havoc_state, span, false);
            havoc_state.assumptions.push(inv_smt);
        }

        let cond_smt = self.encode_expr(cond, &mut havoc_state, span, true);
        let mut step_state = havoc_state.clone();
        step_state.assumptions.push(cond_smt.clone());
        self.loop_invariants_stack.push(invariants.to_vec());
        let exited = self.walk_block(body, &mut step_state);
        self.loop_invariants_stack.pop();
        if !exited {
            let mut mutated_fields = BTreeSet::new();
            collect_mutated_fields(body, &mut mutated_fields);
            for (var, field) in &mutated_fields {
                if let Some(tgt) = havoc_state.env.get(var).cloned() {
                    let sym = self.fresh(&format!("loop_fld_{}", sanitize_ident(field)), "Int");
                    havoc_state.field_vals.insert((tgt, field.clone()), sym);
                }
            }
            for inv in invariants {
                let inv_post = self.encode_expr(inv, &mut step_state, span, false);
                self.emit_obligation(
                    "loop_invariant_preserved",
                    format!("loop invariant preserved: {}", format_expr(inv)),
                    span,
                    &step_state,
                    &inv_post,
                );
            }
        }

        *state = havoc_state;
        // Only assume `(not cond)` after loop exit if the loop body has no early `(break)`.
        if !contains_break(body) {
            state.assumptions.push(format!("(not {cond_smt})"));
        }
    }
}
