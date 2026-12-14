//! SMT-LIB2 verification-condition generation for structured concurrency (`scope`, `join`, `race`,
//! and `async.sleep_ms`).

use crate::expr_smt::{sanitize_ident, smt_sort};
use crate::vcgen::{SymState, VcContext};
use std::collections::BTreeSet;
use terrane_ir::{Expr, HostOp, Span, Stmt, Type, format_expr};

impl VcContext<'_> {
    pub(crate) fn walk_scope(&mut self, body: &[Stmt], state: &mut SymState) -> bool {
        let mut inner = state.clone();
        let always_returns = self.walk_block(body, &mut inner);
        if always_returns {
            return true;
        }
        // Track names shadowed by `let`/`let_mut`/`join` at the scope's top level so
        // shadowing an outer variable never leaks back as a mutation of the outer binding.
        let mut shadowed = BTreeSet::new();
        for stmt in body {
            match stmt {
                Stmt::Let { name, .. } | Stmt::LetMut { name, .. } => {
                    shadowed.insert(name.as_str());
                }
                Stmt::Join {
                    lhs_name, rhs_name, ..
                } => {
                    shadowed.insert(lhs_name.as_str());
                    shadowed.insert(rhs_name.as_str());
                }
                _ => {}
            }
        }
        for (name, sym) in &inner.env {
            if state.env.contains_key(name) && !shadowed.contains(name.as_str()) {
                state.env.insert(name.clone(), sym.clone());
            }
        }
        state.buf_lens = inner.buf_lens;
        state.field_vals = inner.field_vals;
        state.enum_tags = inner.enum_tags;
        state.enum_payloads = inner.enum_payloads;
        state.assumptions = inner.assumptions;
        false
    }

    pub(crate) fn walk_join(
        &mut self,
        lhs_name: &str,
        lhs_expr: &Expr,
        rhs_name: &str,
        rhs_expr: &Expr,
        span: Span,
        state: &mut SymState,
    ) {
        let lhs_ty = self.infer_expr_type_smt(lhs_expr, state);
        let lhs_smt = self.encode_expr(lhs_expr, state, span, true);

        let rhs_ty = self.infer_expr_type_smt(rhs_expr, state);
        let rhs_smt = self.encode_expr(rhs_expr, state, span, true);

        state.env.insert(lhs_name.to_owned(), lhs_smt);
        if let Some(ty) = lhs_ty {
            state.var_types.insert(lhs_name.to_owned(), ty);
        }
        state.env.insert(rhs_name.to_owned(), rhs_smt);
        if let Some(ty) = rhs_ty {
            state.var_types.insert(rhs_name.to_owned(), ty);
        }
    }

    pub(crate) fn encode_race(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let res_ty = self.infer_expr_type_smt(lhs, state);
        let l = self.encode_expr(lhs, state, span, emit_checks);
        let r = self.encode_expr(rhs, state, span, emit_checks);

        let pick = self.fresh("race_pick", "Bool");
        let sort = res_ty.as_ref().map_or("Int", smt_sort);
        let res = self.fresh("race_res", sort);
        state
            .assumptions
            .push(format!("(= {res} (ite {pick} {l} {r}))"));

        if matches!(res_ty, Some(Type::Buf | Type::Bytes)) {
            let l_len = self.buf_len_sym(&l, state);
            let r_len = self.buf_len_sym(&r, state);
            let res_len = self.fresh("len_race", "Int");
            state
                .assumptions
                .push(format!("(= {res_len} (ite {pick} {l_len} {r_len}))"));
            state.buf_lens.insert(res.clone(), res_len);
        }

        if let Some(Type::Named(ename)) = &res_ty
            && self.enums.contains_key(ename.as_str())
        {
            let (l_tag, _) = self.enum_tag_sym(lhs, &l, state);
            let (r_tag, _) = self.enum_tag_sym(rhs, &r, state);
            let res_tag = self.fresh("tag_race", "Int");
            state
                .assumptions
                .push(format!("(= {res_tag} (ite {pick} {l_tag} {r_tag}))"));
            state.enum_tags.insert(res.clone(), res_tag);
        }

        if let Some(Type::Named(sname)) = &res_ty
            && let Some(st) = self.structs.get(sname.as_str())
        {
            let fields: Vec<(String, &'static str)> = st
                .fields
                .iter()
                .map(|f| (f.name.clone(), smt_sort(&f.ty)))
                .collect();
            for (fname, fsort) in fields {
                if let (Some(lv), Some(rv)) = (
                    state.field_vals.get(&(l.clone(), fname.clone())).cloned(),
                    state.field_vals.get(&(r.clone(), fname.clone())).cloned(),
                ) {
                    let f_sym = self.fresh(&format!("race_fld_{}", sanitize_ident(&fname)), fsort);
                    state
                        .assumptions
                        .push(format!("(= {f_sym} (ite {pick} {lv} {rv}))"));
                    state.field_vals.insert((res.clone(), fname), f_sym);
                }
            }
        }

        res
    }

    pub(crate) fn encode_host_op(
        &mut self,
        op: HostOp,
        args: &[Expr],
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let encoded_args: Vec<String> = args
            .iter()
            .map(|a| self.encode_expr(a, state, span, emit_checks))
            .collect();
        if op == HostOp::AsyncSleepMs
            && emit_checks
            && let Some(ms_smt) = encoded_args.first()
        {
            self.emit_obligation(
                "async_sleep_non_negative",
                format!("async.sleep_ms duration >= 0 for {}", format_expr(&args[0])),
                span,
                state,
                &format!("(>= {ms_smt} 0)"),
            );
        }
        self.fresh("host_ret", "Int")
    }
}
