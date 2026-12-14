//! Static checking for structured concurrency (`scope`, `join`, `race`) and data-race freedom.

use crate::checker::{Binding, Checker};
use crate::expr_check::ExprCtx;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Effect, Expr, Function, ParamMode, Span, Stmt, Type};

impl Checker {
    pub(crate) fn check_scope_stmt(
        &mut self,
        body: &[Stmt],
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) -> bool {
        if !func.effects.contains(&Effect::Async) {
            self.error(
                "E0301",
                &func.name,
                span,
                "(scope ...) requires capability 'async'".to_owned(),
                &format!("add 'async' to (eff ...) on '{}'", func.name),
            );
        }
        let mut scope_env = env.clone();
        let always_returns = self.check_block(body, func, &mut scope_env);
        for (name, binding) in env.iter_mut() {
            if !always_returns && scope_env.get(name).is_some_and(|b| b.moved) {
                binding.moved = true;
            }
        }
        always_returns
    }

    pub(crate) fn check_join_stmt(
        &mut self,
        lhs: (&str, &Expr),
        rhs: (&str, &Expr),
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        let (lhs_name, lhs_expr) = lhs;
        let (rhs_name, rhs_expr) = rhs;
        if !func.effects.contains(&Effect::Async) {
            self.error(
                "E0301",
                &func.name,
                span,
                "(join ...) requires capability 'async'".to_owned(),
                &format!("add 'async' to (eff ...) on '{}'", func.name),
            );
        }
        if lhs_name == rhs_name && lhs_name != "_" {
            self.error(
                "E0002",
                &func.name,
                span,
                format!("duplicate join binding '{lhs_name}'"),
                "give both branches of (join ...) distinct binding names",
            );
        }

        self.check_concurrent_aliasing(lhs_expr, rhs_expr, "join", func, span);

        let mut lhs_env = env.clone();
        let mut rhs_env = env.clone();
        let lhs_ty = self.check_expr(lhs_expr, None, func, span, &mut lhs_env, false);
        let rhs_ty = self.check_expr(rhs_expr, None, func, span, &mut rhs_env, false);

        propagate_concurrent_moves(env, &lhs_env, &rhs_env);

        if let Some(ty) = lhs_ty {
            env.insert(
                lhs_name.to_owned(),
                Binding {
                    ty,
                    mutable: false,
                    can_mutate_buf: true,
                    moved: false,
                },
            );
        }
        if let Some(ty) = rhs_ty {
            env.insert(
                rhs_name.to_owned(),
                Binding {
                    ty,
                    mutable: false,
                    can_mutate_buf: true,
                    moved: false,
                },
            );
        }
    }

    pub(crate) fn check_race_expr(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<Type>,
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        if ctx.pure_only {
            self.error(
                "E0302",
                &ctx.func.name,
                ctx.span,
                "(race ...) cannot be used inside a pure contract".to_owned(),
                "remove (race ...) from req/ens/inv/assert",
            );
        } else if !ctx.func.effects.contains(&Effect::Async) {
            self.error(
                "E0301",
                &ctx.func.name,
                ctx.span,
                "(race ...) requires capability 'async'".to_owned(),
                &format!("add 'async' to (eff ...) on '{}'", ctx.func.name),
            );
        }

        self.check_concurrent_aliasing(lhs, rhs, "race", ctx.func, ctx.span);

        let mut lhs_env = env.clone();
        let mut rhs_env = env.clone();
        let lhs_ty = self.check_expr_ctx(lhs, expected.clone(), ctx, &mut lhs_env);
        let rhs_ty = self.check_expr_ctx(rhs, lhs_ty.clone().or(expected), ctx, &mut rhs_env);

        propagate_concurrent_moves(env, &lhs_env, &rhs_env);

        if let (Some(lt), Some(rt)) = (&lhs_ty, &rhs_ty)
            && lt != rt
        {
            self.error(
                "E0102",
                &ctx.func.name,
                ctx.span,
                format!("race branch type mismatch: '{lt}' vs '{rt}'"),
                "ensure both (race ...) branches produce the exact same type",
            );
        }
        lhs_ty.or(rhs_ty)
    }

    fn check_concurrent_aliasing(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        construct: &str,
        func: &Function,
        span: Span,
    ) {
        let mut lhs_reads = BTreeSet::new();
        let mut lhs_writes = BTreeSet::new();
        self.collect_expr_accesses(lhs, &mut lhs_reads, &mut lhs_writes);

        let mut rhs_reads = BTreeSet::new();
        let mut rhs_writes = BTreeSet::new();
        self.collect_expr_accesses(rhs, &mut rhs_reads, &mut rhs_writes);

        let mut conflicts = BTreeSet::new();
        for v in &lhs_writes {
            if rhs_reads.contains(v) || rhs_writes.contains(v) {
                conflicts.insert(v.clone());
            }
        }
        for v in &rhs_writes {
            if lhs_reads.contains(v) || lhs_writes.contains(v) {
                conflicts.insert(v.clone());
            }
        }
        for var in conflicts {
            self.error(
                "E0204",
                &func.name,
                span,
                format!("concurrent borrow/move conflict on '{var}' across ({construct} ...) branches"),
                "only share immutable (ref)/(val) bindings across concurrent branches; do not mutate or move the same resource concurrently",
            );
        }
    }

    fn collect_expr_accesses(
        &self,
        expr: &Expr,
        reads: &mut BTreeSet<String>,
        writes: &mut BTreeSet<String>,
    ) {
        match expr {
            Expr::Var(name) => {
                reads.insert(name.clone());
            }
            Expr::Call { callee, args } => {
                let params = self.sigs.get(callee).map(|s| s.params.as_slice());
                for (idx, arg) in args.iter().enumerate() {
                    if params.is_some_and(|ps| {
                        ps.get(idx)
                            .is_some_and(|(m, _)| matches!(m, ParamMode::Mut | ParamMode::Mv))
                    }) {
                        self.collect_all_vars(arg, writes);
                    }
                    self.collect_expr_accesses(arg, reads, writes);
                }
            }
            Expr::Unary { arg, .. }
            | Expr::Alloc { count: arg }
            | Expr::AllocBytes { count: arg }
            | Expr::BufLen { buf: arg }
            | Expr::GetField { target: arg, .. }
            | Expr::IsVariant { target: arg, .. }
            | Expr::EnumTag { target: arg } => {
                self.collect_expr_accesses(arg, reads, writes);
            }
            Expr::Binary { lhs, rhs, .. }
            | Expr::Race { lhs, rhs }
            | Expr::Load {
                buf: lhs,
                index: rhs,
            }
            | Expr::LoadU8 {
                buf: lhs,
                index: rhs,
            } => {
                self.collect_expr_accesses(lhs, reads, writes);
                self.collect_expr_accesses(rhs, reads, writes);
            }
            Expr::Select {
                cond,
                then_val,
                else_val,
            } => {
                self.collect_expr_accesses(cond, reads, writes);
                self.collect_expr_accesses(then_val, reads, writes);
                self.collect_expr_accesses(else_val, reads, writes);
            }
            Expr::Host { args, .. }
            | Expr::NewStruct { args, .. }
            | Expr::MakeEnum { args, .. } => {
                for a in args {
                    self.collect_expr_accesses(a, reads, writes);
                }
            }
            Expr::Int(_)
            | Expr::Int32(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Unit
            | Expr::Str(_)
            | Expr::Hole(_) => {}
        }
    }

    fn collect_all_vars(&self, expr: &Expr, out: &mut BTreeSet<String>) {
        let mut dummy = BTreeSet::new();
        self.collect_expr_accesses(expr, out, &mut dummy);
    }
}

fn propagate_concurrent_moves(
    env: &mut BTreeMap<String, Binding>,
    lhs_env: &BTreeMap<String, Binding>,
    rhs_env: &BTreeMap<String, Binding>,
) {
    for (name, binding) in env.iter_mut() {
        let moved_lhs = lhs_env.get(name).is_some_and(|b| b.moved);
        let moved_rhs = rhs_env.get(name).is_some_and(|b| b.moved);
        if moved_lhs || moved_rhs {
            binding.moved = true;
        }
    }
}
