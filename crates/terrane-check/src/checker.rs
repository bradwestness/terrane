//! Module, function, and statement checking (types, ownership/borrowing, and control flow).

use crate::diag::{CheckReport, Diagnostic, HoleReport, Severity};
use crate::enum_check::{EnumSig, collect_enums};
use crate::struct_check::{collect_consts, collect_structs};
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Effect, Expr, Function, Module, ParamMode, Span, Stmt, Type};

#[derive(Debug, Clone)]
pub(crate) struct Binding {
    pub(crate) ty: Type,
    pub(crate) mutable: bool,
    pub(crate) can_mutate_buf: bool,
    pub(crate) moved: bool,
}

pub(crate) struct FnSig {
    pub(crate) params: Vec<(ParamMode, Type)>,
    pub(crate) effects: BTreeSet<Effect>,
    pub(crate) ret: Type,
}

pub(crate) struct StructSig {
    pub(crate) fields: Vec<(String, Type)>,
}

pub(crate) struct Checker {
    pub(crate) sigs: BTreeMap<String, FnSig>,
    pub(crate) structs: BTreeMap<String, StructSig>,
    pub(crate) enums: BTreeMap<String, EnumSig>,
    pub(crate) consts: BTreeMap<String, Type>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) holes: Vec<HoleReport>,
    pub(crate) loop_depth: usize,
}

/// Checks every function in `module` for type safety, ownership/aliasing discipline,
/// capability/effect confinement, and return-path completeness.
#[must_use]
pub fn check_module(module: &Module) -> CheckReport {
    let mut sigs = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let structs = collect_structs(module, &mut diagnostics);
    let enums = collect_enums(module, &structs, &mut diagnostics);
    let consts = collect_consts(module, &structs, &enums, &mut diagnostics);

    for func in &module.functions {
        if sigs.contains_key(&func.name) {
            diagnostics.push(Diagnostic {
                code: "E0001".to_owned(),
                severity: Severity::Error,
                function: func.name.clone(),
                span: func.span,
                message: format!("duplicate function definition '{}'", func.name),
                help: "rename or remove the duplicate function".to_owned(),
            });
            continue;
        }
        sigs.insert(
            func.name.clone(),
            FnSig {
                params: func.params.iter().map(|p| (p.mode, p.ty.clone())).collect(),
                effects: func.effects.clone(),
                ret: func.ret.clone(),
            },
        );
    }

    let mut checker = Checker {
        sigs,
        structs,
        enums,
        consts,
        diagnostics,
        holes: Vec::new(),
        loop_depth: 0,
    };

    for st in &module.structs {
        for f in &st.fields {
            checker.check_type_exists(&f.ty, &st.name, st.span);
        }
    }
    checker.validate_enum_defs(module);

    for func in &module.functions {
        checker.check_function(func);
    }

    let ok = checker
        .diagnostics
        .iter()
        .all(|d| d.severity != Severity::Error)
        && checker.holes.is_empty();

    CheckReport {
        module: module.name.clone(),
        ok,
        diagnostics: checker.diagnostics,
        holes: checker.holes,
    }
}

impl Checker {
    pub(crate) fn error(&mut self, code: &str, func: &str, span: Span, msg: String, help: &str) {
        self.diagnostics.push(Diagnostic {
            code: code.to_owned(),
            severity: Severity::Error,
            function: func.to_owned(),
            span,
            message: msg,
            help: help.to_owned(),
        });
    }

    pub(crate) fn expect_type(
        &mut self,
        actual: Option<Type>,
        expected: &Type,
        func: &Function,
        span: Span,
        ctx: &str,
    ) {
        if let Some(got) = actual
            && &got != expected
        {
            self.error(
                "E0102",
                &func.name,
                span,
                format!("{ctx} type mismatch: expected '{expected}', got '{got}'"),
                &format!("provide an expression of type '{expected}'"),
            );
        }
    }

    fn check_function(&mut self, func: &Function) {
        self.check_type_exists(&func.ret, &func.name, func.span);
        let mut env = BTreeMap::new();
        for p in &func.params {
            self.check_type_exists(&p.ty, &func.name, func.span);
            if self.is_resource_type(&p.ty) && p.mode == ParamMode::Val {
                self.error(
                    "E0200",
                    &func.name,
                    func.span,
                    format!(
                        "resource param '{}' of type '{}' cannot use mode 'val'",
                        p.name, p.ty
                    ),
                    "use mode 'mv', 'mut', or 'ref' for buffer parameters",
                );
            }
            if env.contains_key(&p.name) {
                self.error(
                    "E0002",
                    &func.name,
                    func.span,
                    format!("duplicate parameter '{}'", p.name),
                    "give every parameter a distinct name",
                );
            }
            env.insert(
                p.name.clone(),
                Binding {
                    ty: p.ty.clone(),
                    mutable: p.mode == ParamMode::Mut,
                    can_mutate_buf: matches!(p.mode, ParamMode::Mv | ParamMode::Mut),
                    moved: false,
                },
            );
        }
        for (cname, cty) in &self.consts {
            env.entry(cname.clone()).or_insert_with(|| Binding {
                ty: cty.clone(),
                mutable: false,
                can_mutate_buf: false,
                moved: false,
            });
        }

        for req in &func.requires {
            let mut contract_env = env.clone();
            let ty = self.check_expr(
                req,
                Some(Type::Bool),
                func,
                func.span,
                &mut contract_env,
                true,
            );
            self.expect_type(ty, &Type::Bool, func, func.span, "precondition (req)");
        }

        for ens in &func.ensures {
            let mut contract_env = env.clone();
            contract_env.insert(
                "result".to_owned(),
                Binding {
                    ty: func.ret.clone(),
                    mutable: false,
                    can_mutate_buf: false,
                    moved: false,
                },
            );
            let ty = self.check_expr(
                ens,
                Some(Type::Bool),
                func,
                func.span,
                &mut contract_env,
                true,
            );
            self.expect_type(ty, &Type::Bool, func, func.span, "postcondition (ens)");
        }

        let returns = self.check_block(&func.body, func, &mut env);
        if !returns && func.ret != Type::Unit {
            self.error(
                "E0109",
                &func.name,
                func.span,
                format!(
                    "function '{}' may exit without returning '{}'",
                    func.name, func.ret
                ),
                "add an explicit (ret <expr>) on every control-flow path",
            );
        }
    }

    pub(crate) fn check_block(
        &mut self,
        stmts: &[Stmt],
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) -> bool {
        let mut always_returns = false;
        for stmt in stmts {
            if self.check_stmt(stmt, func, env) {
                always_returns = true;
            }
        }
        always_returns
    }

    fn check_stmt(
        &mut self,
        stmt: &Stmt,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) -> bool {
        match stmt {
            Stmt::Let { name, value, span } => {
                self.check_let_stmt(name, value, false, *span, func, env);
                false
            }
            Stmt::LetMut { name, value, span } => {
                self.check_let_stmt(name, value, true, *span, func, env);
                false
            }
            Stmt::Set { name, value, span } => {
                self.check_set_stmt(name, value, *span, func, env);
                false
            }
            Stmt::Store { .. }
            | Stmt::StoreU8 { .. }
            | Stmt::CopyBytes { .. }
            | Stmt::SetField { .. } => {
                self.check_mem_stmt(stmt, func, env);
                false
            }
            Stmt::Break { span } => {
                self.check_loop_jump("break", *span, func);
                false
            }
            Stmt::Continue { span } => {
                self.check_loop_jump("continue", *span, func);
                false
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                span,
            } => self.check_if_stmt(cond, then_branch, else_branch, *span, func, env),
            Stmt::Match {
                scrutinee,
                arms,
                span,
            } => self.check_match_stmt(scrutinee, arms, *span, func, env),
            Stmt::While {
                invariants,
                cond,
                body,
                span,
            } => {
                self.check_while_stmt(invariants, cond, body, *span, func, env);
                false
            }
            Stmt::Scope { body, span } => self.check_scope_stmt(body, *span, func, env),
            Stmt::Join {
                lhs_name,
                lhs_expr,
                rhs_name,
                rhs_expr,
                span,
            } => {
                self.check_join_stmt((lhs_name, lhs_expr), (rhs_name, rhs_expr), *span, func, env);
                false
            }
            Stmt::Assert { pred, span } => {
                let ty = self.check_expr(pred, Some(Type::Bool), func, *span, env, true);
                self.expect_type(ty, &Type::Bool, func, *span, "assertion (assert)");
                false
            }
            Stmt::Expr { expr, span } => {
                let _ = self.check_expr(expr, None, func, *span, env, false);
                false
            }
            Stmt::Ret { value, span } => {
                let ty = self.check_expr(value, Some(func.ret.clone()), func, *span, env, false);
                self.expect_type(ty, &func.ret, func, *span, "return value");
                true
            }
        }
    }

    fn check_mem_stmt(
        &mut self,
        stmt: &Stmt,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        match stmt {
            Stmt::Store {
                buf,
                index,
                value,
                span,
            } => self.check_store_stmt((buf, index, value), &Type::Buf, *span, func, env),
            Stmt::StoreU8 {
                buf,
                index,
                value,
                span,
            } => self.check_store_stmt((buf, index, value), &Type::Bytes, *span, func, env),
            Stmt::CopyBytes {
                dst,
                dst_off,
                src,
                src_off,
                count,
                span,
            } => self.check_copy_bytes_stmt((dst, dst_off, src, src_off, count), *span, func, env),
            Stmt::SetField {
                target,
                field,
                value,
                span,
            } => self.check_set_field_stmt(target, field, value, *span, func, env),
            _ => {}
        }
    }

    fn check_set_stmt(
        &mut self,
        name: &str,
        value: &Expr,
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        let Some(existing) = env.get(name).cloned() else {
            self.error(
                "E0101",
                &func.name,
                span,
                format!("cannot assign to undefined variable '{name}'"),
                "declare it first with (let_mut ...) or a (mut ...) parameter",
            );
            return;
        };
        if !existing.mutable {
            self.error(
                "E0203",
                &func.name,
                span,
                format!("cannot reassign immutable binding '{name}'"),
                "use (let_mut ...) for mutable locals or (mut ...) for mutable parameters",
            );
        }
        let val_ty = self.check_expr(value, Some(existing.ty.clone()), func, span, env, false);
        self.expect_type(
            val_ty,
            &existing.ty,
            func,
            span,
            &format!("assignment to '{name}'"),
        );
        if let Some(binding) = env.get_mut(name) {
            binding.moved = false;
        }
    }

    fn check_let_stmt(
        &mut self,
        name: &str,
        value: &Expr,
        mutable: bool,
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        if let Some(ty) = self.check_expr(value, None, func, span, env, false) {
            env.insert(
                name.to_owned(),
                Binding {
                    ty,
                    mutable,
                    can_mutate_buf: true,
                    moved: false,
                },
            );
        }
    }

    fn check_loop_jump(&mut self, kw: &str, span: Span, func: &Function) {
        if self.loop_depth == 0 {
            self.error(
                "E0110",
                &func.name,
                span,
                format!("({kw}) is only allowed inside a (while ...) loop"),
                &format!("remove ({kw}) or move it inside a while loop"),
            );
        }
    }

    fn check_if_stmt(
        &mut self,
        cond: &Expr,
        then_branch: &[Stmt],
        else_branch: &[Stmt],
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) -> bool {
        let c_ty = self.check_expr(cond, Some(Type::Bool), func, span, env, false);
        self.expect_type(c_ty, &Type::Bool, func, span, "if condition");

        let mut then_env = env.clone();
        let mut else_env = env.clone();
        let then_ret = self.check_block(then_branch, func, &mut then_env);
        let else_ret = self.check_block(else_branch, func, &mut else_env);

        for (name, binding) in env.iter_mut() {
            let moved_then = !then_ret && then_env.get(name).is_some_and(|b| b.moved);
            let moved_else = !else_ret && else_env.get(name).is_some_and(|b| b.moved);
            if moved_then || moved_else {
                binding.moved = true;
            }
        }
        then_ret && else_ret
    }

    fn check_while_stmt(
        &mut self,
        invariants: &[Expr],
        cond: &Expr,
        body: &[Stmt],
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        for inv in invariants {
            let mut inv_env = env.clone();
            let ty = self.check_expr(inv, Some(Type::Bool), func, span, &mut inv_env, true);
            self.expect_type(ty, &Type::Bool, func, span, "while invariant (inv)");
        }
        let c_ty = self.check_expr(cond, Some(Type::Bool), func, span, env, false);
        self.expect_type(c_ty, &Type::Bool, func, span, "while condition");
        let mut body_env = env.clone();
        self.loop_depth += 1;
        let _ = self.check_block(body, func, &mut body_env);
        self.loop_depth -= 1;
        for (name, binding) in env.iter_mut() {
            if body_env.get(name).is_some_and(|b| b.moved) {
                self.error(
                    "E0205",
                    &func.name,
                    span,
                    format!("resource '{name}' moved inside while loop body"),
                    "borrow with (mut ...) / (ref ...) or re-allocate inside the loop",
                );
                binding.moved = true;
            }
        }
    }
}
