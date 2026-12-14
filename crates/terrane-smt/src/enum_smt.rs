//! SMT-LIB2 encoding for tagged `enum`s (`make`, `is`, `tag`) and path-sensitive `match` merging.

use crate::expr_smt::{sanitize_ident, smt_sort};
use crate::vcgen::{SymState, VcContext};
use terrane_ir::{EnumDef, Expr, MatchArm, MatchPattern, Span, Type};

impl<'a> VcContext<'a> {
    pub(crate) fn init_enum_param(
        &mut self,
        name: &str,
        smt_name: &str,
        ty: &Type,
        state: &mut SymState,
    ) {
        if let Type::Named(ename) = ty
            && let Some(en) = self.enums.get(ename.as_str())
        {
            let count = en.variants.len();
            if en.has_payload() {
                let tag_sym = format!("tag_{}", sanitize_ident(name));
                self.declare_once(tag_sym.clone(), "Int");
                state
                    .assumptions
                    .push(format!("(and (>= {tag_sym} 0) (< {tag_sym} {count}))"));
                state.enum_tags.insert(smt_name.to_owned(), tag_sym);
            } else {
                state
                    .assumptions
                    .push(format!("(and (>= {smt_name} 0) (< {smt_name} {count}))"));
                state
                    .enum_tags
                    .insert(smt_name.to_owned(), smt_name.to_owned());
            }
        }
    }

    pub(crate) fn infer_expr_type_smt(&self, expr: &Expr, state: &SymState) -> Option<Type> {
        match expr {
            Expr::Int(_)
            | Expr::BufLen { .. }
            | Expr::Load { .. }
            | Expr::LoadU8 { .. }
            | Expr::EnumTag { .. } => Some(Type::I64),
            Expr::Int32(_) => Some(Type::I32),
            Expr::Float(_) => Some(Type::F64),
            Expr::Bool(_) | Expr::IsVariant { .. } => Some(Type::Bool),
            Expr::Unit => Some(Type::Unit),
            Expr::Str(_) | Expr::AllocBytes { .. } => Some(Type::Bytes),
            Expr::Alloc { .. } => Some(Type::Buf),
            Expr::Var(name) => state
                .var_types
                .get(name)
                .cloned()
                .or_else(|| self.consts.get(name.as_str()).map(|c| c.ty.clone())),
            Expr::NewStruct { name, .. } => Some(Type::Named(name.clone())),
            Expr::MakeEnum { enum_name, .. } => Some(Type::Named(enum_name.clone())),
            Expr::Call { callee, .. } => self.fns.get(callee.as_str()).map(|f| f.ret.clone()),
            Expr::Select { then_val, .. } | Expr::Race { lhs: then_val, .. } => {
                self.infer_expr_type_smt(then_val, state)
            }
            Expr::GetField { target, field } => {
                if let Some(Type::Named(sname)) = self.infer_expr_type_smt(target, state)
                    && let Some(st) = self.structs.get(sname.as_str())
                {
                    return st
                        .fields
                        .iter()
                        .find(|f| f.name == *field)
                        .map(|f| f.ty.clone());
                }
                None
            }
            Expr::Unary { arg, .. } => self.infer_expr_type_smt(arg, state),
            Expr::Binary { op, lhs, .. } => {
                if op.is_comparison() || op.is_logical() {
                    Some(Type::Bool)
                } else {
                    self.infer_expr_type_smt(lhs, state)
                }
            }
            Expr::Host { op, .. } => Some(op.return_type()),
            Expr::Hole(_) => None,
        }
    }

    fn lookup_enum_for_expr(&self, expr: &Expr, state: &SymState) -> Option<&'a EnumDef> {
        if let Some(Type::Named(ename)) = self.infer_expr_type_smt(expr, state) {
            return self.enums.get(ename.as_str()).copied();
        }
        None
    }

    pub(crate) fn enum_tag_sym(
        &mut self,
        target: &Expr,
        tgt_smt: &str,
        state: &mut SymState,
    ) -> (String, Option<&'a EnumDef>) {
        let enum_def = self.lookup_enum_for_expr(target, state);
        if let Some(existing) = state.enum_tags.get(tgt_smt) {
            return (existing.clone(), enum_def);
        }
        if enum_def.is_some_and(|e| !e.has_payload()) {
            state
                .enum_tags
                .insert(tgt_smt.to_owned(), tgt_smt.to_owned());
            return (tgt_smt.to_owned(), enum_def);
        }
        let tag_sym = format!("tag_{}", sanitize_ident(tgt_smt));
        self.declare_once(tag_sym.clone(), "Int");
        if let Some(en) = enum_def {
            let count = en.variants.len();
            state
                .assumptions
                .push(format!("(and (>= {tag_sym} 0) (< {tag_sym} {count}))"));
        }
        state.enum_tags.insert(tgt_smt.to_owned(), tag_sym.clone());
        (tag_sym, enum_def)
    }

    pub(crate) fn encode_make_enum(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &[Expr],
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let arg_smts: Vec<String> = args
            .iter()
            .map(|a| self.encode_expr(a, state, span, emit_checks))
            .collect();
        let Some(en) = self.enums.get(enum_name).copied() else {
            return self.fresh("enum_unknown", "Int");
        };
        let tag_idx = en.variant_index(variant).map_or(0, |(idx, _)| idx);
        if !en.has_payload() {
            return tag_idx.to_string();
        }
        let sym = self.fresh(&format!("enum_{}", sanitize_ident(enum_name)), "Int");
        state.enum_tags.insert(sym.clone(), tag_idx.to_string());
        for (idx, val_smt) in arg_smts.into_iter().enumerate() {
            state
                .enum_payloads
                .insert((sym.clone(), tag_idx, idx), val_smt);
        }
        sym
    }

    pub(crate) fn encode_is_variant(
        &mut self,
        target: &Expr,
        variant: &str,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let tgt_smt = self.encode_expr(target, state, span, emit_checks);
        let (tag_sym, enum_def) = self.enum_tag_sym(target, &tgt_smt, state);
        let vidx = enum_def
            .and_then(|e| e.variant_index(variant).map(|(i, _)| i))
            .or_else(|| {
                self.enums
                    .values()
                    .find_map(|e| e.variant_index(variant).map(|(i, _)| i))
            })
            .unwrap_or(0);
        format!("(= {tag_sym} {vidx})")
    }

    pub(crate) fn encode_enum_tag(
        &mut self,
        target: &Expr,
        state: &mut SymState,
        span: Span,
        emit_checks: bool,
    ) -> String {
        let tgt_smt = self.encode_expr(target, state, span, emit_checks);
        let (tag_sym, _) = self.enum_tag_sym(target, &tgt_smt, state);
        tag_sym
    }

    pub(crate) fn walk_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        span: Span,
        state: &mut SymState,
    ) -> bool {
        let scrut_smt = self.encode_expr(scrutinee, state, span, true);
        let (tag_sym, enum_def) = self.enum_tag_sym(scrutinee, &scrut_smt, state);
        let base_assumptions = state.assumptions.len();
        let mut matched_tags: Vec<usize> = Vec::new();
        let mut live_arms: Vec<(String, SymState)> = Vec::new();

        for arm in arms {
            let mut arm_state = state.clone();
            let arm_cond = match &arm.pattern {
                MatchPattern::Variant { variant, bindings } => {
                    let vinfo = enum_def
                        .and_then(|e| e.variant_index(variant))
                        .or_else(|| self.enums.values().find_map(|e| e.variant_index(variant)));
                    let vidx = vinfo.map_or(0, |(i, _)| i);
                    matched_tags.push(vidx);
                    if let Some((_, vdef)) = vinfo {
                        self.bind_match_payloads(
                            &scrut_smt,
                            vidx,
                            bindings,
                            &vdef.fields,
                            &mut arm_state,
                        );
                    }
                    format!("(= {tag_sym} {vidx})")
                }
                MatchPattern::Wildcard => wildcard_cond(&tag_sym, &matched_tags),
            };
            arm_state.assumptions.push(arm_cond.clone());
            let exited = self.walk_block(&arm.body, &mut arm_state);
            if !exited {
                live_arms.push((arm_cond, arm_state));
            }
        }

        if live_arms.is_empty() {
            return true;
        }
        if live_arms.len() == 1 {
            *state = live_arms.remove(0).1;
            return false;
        }
        self.merge_match_arms(state, base_assumptions, &live_arms);
        false
    }

    fn bind_match_payloads(
        &mut self,
        scrut_smt: &str,
        vidx: usize,
        bindings: &[String],
        field_tys: &[Type],
        arm_state: &mut SymState,
    ) {
        for (idx, (bname, fty)) in bindings.iter().zip(field_tys.iter()).enumerate() {
            if bname == "_" {
                continue;
            }
            let key = (scrut_smt.to_owned(), vidx, idx);
            let pay_sym = if let Some(existing) = arm_state.enum_payloads.get(&key) {
                existing.clone()
            } else {
                let sym = format!("pay_{}_v{vidx}_{idx}", sanitize_ident(scrut_smt));
                self.declare_once(sym.clone(), smt_sort(fty));
                arm_state.enum_payloads.insert(key, sym.clone());
                sym
            };
            if matches!(fty, Type::Buf | Type::Bytes) {
                let _ = self.buf_len_sym(&pay_sym, arm_state);
            }
            self.init_enum_param(bname, &pay_sym, fty, arm_state);
            arm_state.env.insert(bname.clone(), pay_sym);
            arm_state.var_types.insert(bname.clone(), fty.clone());
        }
    }

    fn merge_match_arms(
        &mut self,
        base: &mut SymState,
        base_assumptions: usize,
        live_arms: &[(String, SymState)],
    ) {
        for (cond, arm_state) in live_arms {
            if let Some(extra) = arm_state.assumptions.get(base_assumptions + 1..) {
                for a in extra {
                    base.assumptions.push(format!("(=> {cond} {a})"));
                }
            }
        }

        let var_keys: Vec<String> = base.env.keys().cloned().collect();
        for k in var_keys {
            let vals: Vec<String> = live_arms
                .iter()
                .filter_map(|(_, s)| s.env.get(&k).cloned())
                .collect();
            if vals.len() == live_arms.len() && vals.iter().any(|v| v != &vals[0]) {
                let var_ty = base.var_types.get(&k).cloned();
                let sort = var_ty.as_ref().map_or("Int", smt_sort);
                let merged = self.fresh(&format!("phi_{}", sanitize_ident(&k)), sort);
                let ite = build_ite_chain(live_arms, &vals);
                base.assumptions.push(format!("(= {merged} {ite})"));
                self.merge_match_enum_metadata(base, &merged, var_ty.as_ref(), live_arms, &vals);
                base.env.insert(k, merged);
            }
        }

        let mut fkeys: Vec<(String, String)> = live_arms
            .iter()
            .flat_map(|(_, s)| s.field_vals.keys().cloned())
            .collect();
        fkeys.sort();
        fkeys.dedup();
        for fk in fkeys {
            let vals: Vec<String> = live_arms
                .iter()
                .filter_map(|(_, s)| s.field_vals.get(&fk).cloned())
                .collect();
            if vals.len() == live_arms.len() && vals.iter().any(|v| v != &vals[0]) {
                let sort = self.infer_field_sort(&fk.1);
                let merged = self.fresh(&format!("phi_fld_{}", sanitize_ident(&fk.1)), sort);
                let ite = build_ite_chain(live_arms, &vals);
                base.assumptions.push(format!("(= {merged} {ite})"));
                base.field_vals.insert(fk, merged);
            }
        }
    }

    pub(crate) fn merge_states(
        &mut self,
        base: &mut SymState,
        cond_smt: &str,
        then_state: &SymState,
        else_state: &SymState,
    ) {
        let base_assumptions = base.assumptions.len();
        if let Some(extra) = then_state.assumptions.get(base_assumptions + 1..) {
            for a in extra {
                base.assumptions.push(format!("(=> {cond_smt} {a})"));
            }
        }
        if let Some(extra) = else_state.assumptions.get(base_assumptions + 1..) {
            for a in extra {
                base.assumptions.push(format!("(=> (not {cond_smt}) {a})"));
            }
        }

        let keys: Vec<String> = base.env.keys().cloned().collect();
        for k in keys {
            if let (Some(t), Some(e)) = (then_state.env.get(&k), else_state.env.get(&k))
                && t != e
            {
                let var_ty = base.var_types.get(&k).cloned();
                let sort = var_ty.as_ref().map_or("Int", smt_sort);
                let merged = self.fresh(&format!("phi_{}", sanitize_ident(&k)), sort);
                base.assumptions
                    .push(format!("(= {merged} (ite {cond_smt} {t} {e}))"));
                self.merge_enum_value_metadata(
                    base,
                    &merged,
                    var_ty.as_ref(),
                    cond_smt,
                    (t, then_state),
                    (e, else_state),
                );
                base.env.insert(k, merged);
            }
        }
        self.merge_field_vals(base, cond_smt, then_state, else_state);
    }

    fn merge_enum_value_metadata(
        &mut self,
        base: &mut SymState,
        merged: &str,
        var_ty: Option<&Type>,
        cond_smt: &str,
        (t_sym, then_state): (&str, &SymState),
        (e_sym, else_state): (&str, &SymState),
    ) {
        let Some(Type::Named(ename)) = var_ty else {
            return;
        };
        let Some(en) = self.enums.get(ename.as_str()).copied() else {
            return;
        };
        if !en.has_payload() {
            base.enum_tags.insert(merged.to_owned(), merged.to_owned());
            return;
        }
        if let (Some(tt), Some(et)) = (
            then_state.enum_tags.get(t_sym),
            else_state.enum_tags.get(e_sym),
        ) {
            let tag_m = self.fresh(&format!("phi_tag_{}", sanitize_ident(merged)), "Int");
            base.assumptions
                .push(format!("(= {tag_m} (ite {cond_smt} {tt} {et}))"));
            base.enum_tags.insert(merged.to_owned(), tag_m);
        }
        for (vidx, vdef) in en.variants.iter().enumerate() {
            for (idx, fty) in vdef.fields.iter().enumerate() {
                let tp = then_state.enum_payloads.get(&(t_sym.to_owned(), vidx, idx));
                let ep = else_state.enum_payloads.get(&(e_sym.to_owned(), vidx, idx));
                if tp.is_none() && ep.is_none() {
                    continue;
                }
                let pm = self.fresh(
                    &format!("phi_pay_{}_v{vidx}_{idx}", sanitize_ident(merged)),
                    smt_sort(fty),
                );
                if let Some(tv) = tp {
                    base.assumptions
                        .push(format!("(=> {cond_smt} (= {pm} {tv}))"));
                }
                if let Some(ev) = ep {
                    base.assumptions
                        .push(format!("(=> (not {cond_smt}) (= {pm} {ev}))"));
                }
                base.enum_payloads
                    .insert((merged.to_owned(), vidx, idx), pm);
            }
        }
    }

    fn merge_match_enum_metadata(
        &mut self,
        base: &mut SymState,
        merged: &str,
        var_ty: Option<&Type>,
        live_arms: &[(String, SymState)],
        arm_syms: &[String],
    ) {
        let Some(Type::Named(ename)) = var_ty else {
            return;
        };
        let Some(en) = self.enums.get(ename.as_str()).copied() else {
            return;
        };
        if !en.has_payload() {
            base.enum_tags.insert(merged.to_owned(), merged.to_owned());
            return;
        }
        let tags: Vec<String> = live_arms
            .iter()
            .zip(arm_syms.iter())
            .filter_map(|((_, st), sym)| st.enum_tags.get(sym).cloned())
            .collect();
        if tags.len() == live_arms.len() {
            let tag_m = self.fresh(&format!("phi_tag_{}", sanitize_ident(merged)), "Int");
            let ite = build_ite_chain(live_arms, &tags);
            base.assumptions.push(format!("(= {tag_m} {ite})"));
            base.enum_tags.insert(merged.to_owned(), tag_m);
        }
        for (vidx, vdef) in en.variants.iter().enumerate() {
            for (idx, fty) in vdef.fields.iter().enumerate() {
                let any = live_arms
                    .iter()
                    .zip(arm_syms.iter())
                    .any(|((_, st), sym)| st.enum_payloads.contains_key(&(sym.clone(), vidx, idx)));
                if !any {
                    continue;
                }
                let pm = self.fresh(
                    &format!("phi_pay_{}_v{vidx}_{idx}", sanitize_ident(merged)),
                    smt_sort(fty),
                );
                for ((cond, st), sym) in live_arms.iter().zip(arm_syms.iter()) {
                    if let Some(pv) = st.enum_payloads.get(&(sym.clone(), vidx, idx)) {
                        base.assumptions.push(format!("(=> {cond} (= {pm} {pv}))"));
                    }
                }
                base.enum_payloads
                    .insert((merged.to_owned(), vidx, idx), pm);
            }
        }
    }
}

fn wildcard_cond(tag_sym: &str, matched: &[usize]) -> String {
    if matched.is_empty() {
        return "true".to_owned();
    }
    if matched.len() == 1 {
        return format!("(not (= {tag_sym} {}))", matched[0]);
    }
    let parts: Vec<String> = matched
        .iter()
        .map(|i| format!("(not (= {tag_sym} {i}))"))
        .collect();
    format!("(and {})", parts.join(" "))
}

fn build_ite_chain(live_arms: &[(String, SymState)], vals: &[String]) -> String {
    let mut acc = vals[vals.len() - 1].clone();
    for i in (0..vals.len() - 1).rev() {
        acc = format!("(ite {} {} {acc})", live_arms[i].0, vals[i]);
    }
    acc
}
