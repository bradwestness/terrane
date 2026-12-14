//! Expression type checking, capability verification, aliasing checks, and typed-hole capture.

use crate::checker::{Binding, Checker};
use crate::diag::{BindingInfo, HoleReport};
use std::collections::BTreeMap;
use terrane_ir::{BinOp, Effect, Expr, Function, HostOp, ParamMode, Span, Type, UnOp};

#[derive(Clone, Copy)]
pub(crate) struct ExprCtx<'a> {
    pub(crate) func: &'a Function,
    pub(crate) span: Span,
    pub(crate) pure_only: bool,
}

impl Checker {
    pub(crate) fn check_expr(
        &mut self,
        expr: &Expr,
        expected: Option<Type>,
        func: &Function,
        span: Span,
        env: &mut BTreeMap<String, Binding>,
        pure_only: bool,
    ) -> Option<Type> {
        let ctx = ExprCtx {
            func,
            span,
            pure_only,
        };
        self.check_expr_ctx(expr, expected, ctx, env)
    }

    pub(crate) fn check_expr_ctx(
        &mut self,
        expr: &Expr,
        expected: Option<Type>,
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        match expr {
            Expr::Int(_) => Some(Type::I64),
            Expr::Int32(_) => Some(Type::I32),
            Expr::Float(_) => Some(Type::F64),
            Expr::Bool(_) => Some(Type::Bool),
            Expr::Unit => Some(Type::Unit),
            Expr::Str(_) => Some(Type::Bytes),
            Expr::Var(name) => self.check_var(name, ctx, env),
            Expr::Hole(name) => {
                self.record_hole(name, expected.clone(), ctx.func, env);
                expected
            }
            Expr::Unary { op, arg } => self.check_unary(*op, arg, ctx, env),
            Expr::Binary { op, lhs, rhs } => self.check_binary(*op, lhs, rhs, ctx, env),
            Expr::Select {
                cond,
                then_val,
                else_val,
            } => {
                let c = self.check_expr_ctx(cond, Some(Type::Bool), ctx, env);
                self.expect_type(c, &Type::Bool, ctx.func, ctx.span, "select condition");
                let t = self.check_expr_ctx(then_val, expected.clone(), ctx, env);
                let e = self.check_expr_ctx(else_val, t.clone().or(expected), ctx, env);
                if let (Some(tt), Some(et)) = (&t, &e)
                    && tt != et
                {
                    self.error(
                        "E0102",
                        &ctx.func.name,
                        ctx.span,
                        format!("select branch type mismatch: '{tt}' vs '{et}'"),
                        "ensure both select branches produce the exact same type",
                    );
                }
                t.or(e)
            }
            Expr::Call { callee, args } => self.check_call(callee, args, ctx, env),
            Expr::Host { op, args } => Some(self.check_host(*op, args, ctx, env)),
            Expr::Alloc { count } => Some(self.check_alloc(count, Type::Buf, ctx, env)),
            Expr::AllocBytes { count } => Some(self.check_alloc(count, Type::Bytes, ctx, env)),
            Expr::Load { buf, index } => {
                let b_ty = self.check_expr_ctx(buf, Some(Type::Buf), ctx, env);
                self.expect_type(b_ty, &Type::Buf, ctx.func, ctx.span, "load buffer");
                let i_ty = self.check_expr_ctx(index, Some(Type::I64), ctx, env);
                self.expect_type(i_ty, &Type::I64, ctx.func, ctx.span, "load index");
                Some(Type::I64)
            }
            Expr::LoadU8 { buf, index } => {
                let b_ty = self.check_expr_ctx(buf, Some(Type::Bytes), ctx, env);
                self.expect_type(b_ty, &Type::Bytes, ctx.func, ctx.span, "load_u8 buffer");
                let i_ty = self.check_expr_ctx(index, Some(Type::I64), ctx, env);
                self.expect_type(i_ty, &Type::I64, ctx.func, ctx.span, "load_u8 index");
                Some(Type::I64)
            }
            Expr::BufLen { buf } => {
                let b_ty = self.check_expr_ctx(buf, None, ctx, env);
                if let Some(got) = b_ty
                    && !matches!(got, Type::Buf | Type::Bytes)
                {
                    self.error(
                        "E0102",
                        &ctx.func.name,
                        ctx.span,
                        format!("len buffer type mismatch: expected 'buf' or 'bytes', got '{got}'"),
                        "pass a 'buf' or 'bytes' value to (len ...)",
                    );
                }
                Some(Type::I64)
            }
            Expr::NewStruct { name, args } => {
                self.check_new_struct(name, args, ctx.func, ctx.span, ctx.pure_only, env)
            }
            Expr::GetField { target, field } => {
                self.check_get_field(target, field, ctx.func, ctx.span, ctx.pure_only, env)
            }
            Expr::MakeEnum {
                enum_name,
                variant,
                args,
            } => {
                let (f, s, p) = (ctx.func, ctx.span, ctx.pure_only);
                self.check_make_enum(enum_name, variant, args, f, s, p, env)
            }
            Expr::IsVariant { target, variant } => {
                Some(self.check_is_variant(target, variant, ctx.func, ctx.span, ctx.pure_only, env))
            }
            Expr::EnumTag { target } => {
                Some(self.check_enum_tag(target, ctx.func, ctx.span, ctx.pure_only, env))
            }
            Expr::Race { lhs, rhs } => self.check_race_expr(lhs, rhs, expected, ctx, env),
        }
    }

    fn check_var(
        &mut self,
        name: &str,
        ctx: ExprCtx<'_>,
        env: &BTreeMap<String, Binding>,
    ) -> Option<Type> {
        let Some(binding) = env.get(name) else {
            self.error(
                "E0101",
                &ctx.func.name,
                ctx.span,
                format!("undefined variable '{name}'"),
                "bind the variable with (let ...) or declare it in (params ...)",
            );
            return None;
        };
        if binding.moved {
            self.error(
                "E0201",
                &ctx.func.name,
                ctx.span,
                format!("use of moved resource '{name}'"),
                "pass as (ref ...) or (mut ...) if the caller must continue using it",
            );
        }
        Some(binding.ty.clone())
    }

    fn record_hole(
        &mut self,
        name: &str,
        expected: Option<Type>,
        func: &Function,
        env: &BTreeMap<String, Binding>,
    ) {
        let bindings = env
            .iter()
            .filter(|(_, b)| !b.moved)
            .map(|(k, b)| BindingInfo {
                name: k.clone(),
                ty: b.ty.clone(),
                mutable: b.mutable,
            })
            .collect();
        self.holes.push(HoleReport {
            name: name.to_owned(),
            function: func.name.clone(),
            expected_type: expected,
            available_effects: func.effects.iter().map(ToString::to_string).collect(),
            bindings_in_scope: bindings,
        });
    }

    fn check_unary(
        &mut self,
        op: UnOp,
        arg: &Expr,
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        match op {
            UnOp::Not => {
                let ty = self.check_expr_ctx(arg, Some(Type::Bool), ctx, env);
                self.expect_type(ty, &Type::Bool, ctx.func, ctx.span, "not operand");
                Some(Type::Bool)
            }
            UnOp::Neg => {
                let ty = self.check_expr_ctx(arg, None, ctx, env)?;
                if !matches!(ty, Type::I32 | Type::I64 | Type::F64) {
                    self.error(
                        "E0103",
                        &ctx.func.name,
                        ctx.span,
                        format!("cannot negate value of type '{ty}'"),
                        "neg requires i32, i64, or f64",
                    );
                }
                Some(ty)
            }
        }
    }

    fn check_binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        if op.is_logical() {
            let l = self.check_expr_ctx(lhs, Some(Type::Bool), ctx, env);
            let r = self.check_expr_ctx(rhs, Some(Type::Bool), ctx, env);
            self.expect_type(l, &Type::Bool, ctx.func, ctx.span, &format!("{op} lhs"));
            self.expect_type(r, &Type::Bool, ctx.func, ctx.span, &format!("{op} rhs"));
            return Some(Type::Bool);
        }

        let l_ty = self.check_expr_ctx(lhs, None, ctx, env);
        let r_ty = self.check_expr_ctx(rhs, l_ty.clone(), ctx, env);
        let (Some(lt), Some(rt)) = (l_ty.clone(), r_ty.clone()) else {
            return if op.is_comparison() {
                Some(Type::Bool)
            } else {
                l_ty.or(r_ty)
            };
        };

        if lt != rt {
            self.error(
                "E0102",
                &ctx.func.name,
                ctx.span,
                format!("binary '{op}' type mismatch: '{lt}' vs '{rt}'"),
                "Terrane has zero implicit coercions; make both operands the same type",
            );
        }

        if op.is_comparison() {
            if matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
                && !matches!(lt, Type::I32 | Type::I64 | Type::F64)
            {
                self.error(
                    "E0103",
                    &ctx.func.name,
                    ctx.span,
                    format!("ordering '{op}' requires numeric operands, got '{lt}'"),
                    "use i32, i64, or f64 operands",
                );
            }
            return Some(Type::Bool);
        }

        if (op == BinOp::Rem || op.is_bitwise()) && !lt.is_int() {
            self.error(
                "E0103",
                &ctx.func.name,
                ctx.span,
                format!("'{op}' requires integer operands, got '{lt}'"),
                "use i32 or i64 operands",
            );
        } else if !matches!(lt, Type::I32 | Type::I64 | Type::F64) {
            self.error(
                "E0103",
                &ctx.func.name,
                ctx.span,
                format!("arithmetic '{op}' requires numeric operands, got '{lt}'"),
                "use i32, i64, or f64 operands",
            );
        }
        Some(lt)
    }

    fn check_call(
        &mut self,
        callee: &str,
        args: &[Expr],
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        let Some(sig) = self.sigs.get(callee) else {
            self.error(
                "E0104",
                &ctx.func.name,
                ctx.span,
                format!("call to unknown function '{callee}'"),
                "define the callee in this module/graph before calling it",
            );
            return None;
        };
        let params = sig.params.clone();
        let callee_effects = sig.effects.clone();
        let ret = sig.ret.clone();

        if ctx.pure_only && !callee_effects.is_empty() {
            self.error(
                "E0302",
                &ctx.func.name,
                ctx.span,
                format!("effectful function '{callee}' cannot be called inside a contract"),
                "contracts (req/ens/inv/assert) must be pure",
            );
        }

        for eff in &callee_effects {
            if !ctx.func.effects.contains(eff) {
                self.error(
                    "E0301",
                    &ctx.func.name,
                    ctx.span,
                    format!("missing capability '{eff}' required by call to '{callee}'"),
                    &format!(
                        "add '{eff}' to ({} ... (eff ...)) or remove the call",
                        ctx.func.name
                    ),
                );
            }
        }

        if args.len() != params.len() {
            self.error(
                "E0105",
                &ctx.func.name,
                ctx.span,
                format!(
                    "function '{callee}' expects {} argument(s), got {}",
                    params.len(),
                    args.len()
                ),
                "match the callee's parameter arity",
            );
            return Some(ret);
        }

        self.check_call_args(callee, args, &params, ctx, env);
        Some(ret)
    }

    fn check_call_args(
        &mut self,
        callee: &str,
        args: &[Expr],
        params: &[(ParamMode, Type)],
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) {
        let mut seen_vars: BTreeMap<String, ParamMode> = BTreeMap::new();
        let mut to_move: Vec<String> = Vec::new();

        for (arg, (mode, expected_ty)) in args.iter().zip(params.iter()) {
            let mode = *mode;
            let actual = self.check_expr_ctx(arg, Some(expected_ty.clone()), ctx, env);
            self.expect_type(
                actual,
                expected_ty,
                ctx.func,
                ctx.span,
                &format!("argument to '{callee}'"),
            );

            if let Expr::Var(v) = arg {
                if let Some(&prev_mode) = seen_vars.get(v)
                    && (matches!(mode, ParamMode::Mut | ParamMode::Mv)
                        || matches!(prev_mode, ParamMode::Mut | ParamMode::Mv))
                {
                    self.error(
                        "E0204",
                        &ctx.func.name,
                        ctx.span,
                        format!("exclusive borrow/move conflict on '{v}' in call to '{callee}'"),
                        "a variable cannot be aliased with a 'mut' or 'mv' argument in the same call",
                    );
                }
                seen_vars.insert(v.clone(), mode);

                if matches!(mode, ParamMode::Mut | ParamMode::Mv)
                    && env
                        .get(v)
                        .is_some_and(|b| !b.can_mutate_buf && self.is_resource_type(&b.ty))
                {
                    self.error(
                        "E0202",
                        &ctx.func.name,
                        ctx.span,
                        format!("cannot pass read-only resource '{v}' as '{mode}' to '{callee}'"),
                        "require 'mut' or 'mv' on the caller's parameter",
                    );
                }
                if mode == ParamMode::Mv && self.is_resource_type(expected_ty) {
                    to_move.push(v.clone());
                }
            }
        }

        for moved_var in to_move {
            if let Some(binding) = env.get_mut(&moved_var) {
                binding.moved = true;
            }
        }
    }

    fn check_host(
        &mut self,
        op: HostOp,
        args: &[Expr],
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Type {
        let req_eff = op.required_effect();
        if ctx.pure_only {
            self.error(
                "E0302",
                &ctx.func.name,
                ctx.span,
                format!("host op '{op}' cannot be used inside a pure contract"),
                "remove host calls from req/ens/inv/assert",
            );
        } else if !ctx.func.effects.contains(&req_eff) {
            self.error(
                "E0301",
                &ctx.func.name,
                ctx.span,
                format!("host op '{op}' requires capability '{req_eff}'"),
                &format!("add '{req_eff}' to (eff ...) on '{}'", ctx.func.name),
            );
        }

        let expected_params = op.param_types();
        if args.len() == expected_params.len() {
            for (arg, expected_ty) in args.iter().zip(expected_params.iter()) {
                let actual = self.check_expr_ctx(arg, Some(expected_ty.clone()), ctx, env);
                self.expect_type(
                    actual,
                    expected_ty,
                    ctx.func,
                    ctx.span,
                    &format!("host '{op}' arg"),
                );
            }
        } else {
            self.error(
                "E0105",
                &ctx.func.name,
                ctx.span,
                format!(
                    "host op '{op}' expects {} argument(s), got {}",
                    expected_params.len(),
                    args.len()
                ),
                "match the host operation signature",
            );
        }
        op.return_type()
    }

    fn check_alloc(
        &mut self,
        count: &Expr,
        out_ty: Type,
        ctx: ExprCtx<'_>,
        env: &mut BTreeMap<String, Binding>,
    ) -> Type {
        if ctx.pure_only {
            self.error(
                "E0302",
                &ctx.func.name,
                ctx.span,
                "cannot allocate inside a pure contract".to_owned(),
                "remove (alloc ...) / (alloc_bytes ...) from req/ens/inv/assert",
            );
        } else if !ctx.func.effects.contains(&Effect::Alloc) {
            self.error(
                "E0301",
                &ctx.func.name,
                ctx.span,
                "arena allocation requires capability 'alloc'".to_owned(),
                &format!("add 'alloc' to (eff ...) on '{}'", ctx.func.name),
            );
        }
        let c_ty = self.check_expr_ctx(count, Some(Type::I64), ctx, env);
        self.expect_type(c_ty, &Type::I64, ctx.func, ctx.span, "alloc count");
        out_ty
    }
}
