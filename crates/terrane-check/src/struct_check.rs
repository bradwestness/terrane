//! Static type, capability, and ownership checking for fixed-layout structs and bulk `copy_bytes`.

use crate::checker::{Binding, Checker, StructSig};
use crate::diag::{Diagnostic, Severity};
use crate::enum_check::EnumSig;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Effect, Expr, Function, Module, Span, Type};

pub(crate) fn collect_consts(
    module: &Module,
    structs: &BTreeMap<String, StructSig>,
    enums: &BTreeMap<String, EnumSig>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<String, Type> {
    let mut consts = BTreeMap::new();
    for c in &module.consts {
        if consts.contains_key(&c.name) {
            diagnostics.push(Diagnostic {
                code: "E0120".to_owned(),
                severity: Severity::Error,
                function: c.name.clone(),
                span: c.span,
                message: format!("duplicate const definition '{}'", c.name),
                help: "rename or remove the duplicate const".to_owned(),
            });
            continue;
        }
        if structs.contains_key(&c.name) || enums.contains_key(&c.name) {
            diagnostics.push(Diagnostic {
                code: "E0120".to_owned(),
                severity: Severity::Error,
                function: c.name.clone(),
                span: c.span,
                message: format!("const '{}' collides with a type of the same name", c.name),
                help: "give module constants distinct names from structs and enums".to_owned(),
            });
            continue;
        }
        consts.insert(c.name.clone(), c.ty.clone());
    }
    consts
}

pub(crate) fn collect_structs(
    module: &Module,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<String, StructSig> {
    let mut structs = BTreeMap::new();
    for st in &module.structs {
        if structs.contains_key(&st.name) {
            diagnostics.push(Diagnostic {
                code: "E0002".to_owned(),
                severity: Severity::Error,
                function: st.name.clone(),
                span: st.span,
                message: format!("duplicate struct definition '{}'", st.name),
                help: "rename or remove the duplicate struct".to_owned(),
            });
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut fields = Vec::with_capacity(st.fields.len());
        for f in &st.fields {
            if !seen.insert(f.name.clone()) {
                diagnostics.push(Diagnostic {
                    code: "E0003".to_owned(),
                    severity: Severity::Error,
                    function: st.name.clone(),
                    span: st.span,
                    message: format!("duplicate field '{}' in struct '{}'", f.name, st.name),
                    help: "give every struct field a distinct name".to_owned(),
                });
                continue;
            }
            fields.push((f.name.clone(), f.ty.clone()));
        }
        structs.insert(st.name.clone(), StructSig { fields });
    }
    structs
}

impl Checker {
    pub(crate) fn check_type_exists(&mut self, ty: &Type, func_name: &str, span: Span) {
        if let Type::Named(name) = ty
            && !self.structs.contains_key(name)
            && !self.enums.contains_key(name)
        {
            self.error(
                "E0106",
                func_name,
                span,
                format!("unknown type '{name}'"),
                "declare `(struct Name ...)` or `(enum Name ...)` at module scope",
            );
        }
    }

    pub(crate) fn check_store_stmt(
        &mut self,
        (buf, index, value): (&Expr, &Expr, &Expr),
        buf_ty: &Type,
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        if let Expr::Var(name) = buf
            && let Some(binding) = env.get(name)
            && !binding.can_mutate_buf
        {
            self.error(
                "E0202",
                &func.name,
                span,
                format!("cannot mutate shared 'ref' buffer '{name}'"),
                "change parameter mode to (mut ...) or (mv ...) to store into this buffer",
            );
        }
        let b_ty = self.check_expr(buf, Some(buf_ty.clone()), func, span, env, false);
        self.expect_type(b_ty, buf_ty, func, span, "store buffer");
        let i_ty = self.check_expr(index, Some(Type::I64), func, span, env, false);
        self.expect_type(i_ty, &Type::I64, func, span, "store index");
        let v_ty = self.check_expr(value, Some(Type::I64), func, span, env, false);
        self.expect_type(v_ty, &Type::I64, func, span, "store value");
    }

    pub(crate) fn check_copy_bytes_stmt(
        &mut self,
        args: (&Expr, &Expr, &Expr, &Expr, &Expr),
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        let (dst, dst_off, src, src_off, count) = args;
        let dst_ty = self.check_expr(dst, Some(Type::Bytes), func, span, env, false);
        self.expect_type(dst_ty, &Type::Bytes, func, span, "copy_bytes dst");
        if let Expr::Var(v) = dst
            && env.get(v).is_some_and(|b| !b.can_mutate_buf)
        {
            self.error(
                "E0202",
                &func.name,
                span,
                format!("cannot copy_bytes into shared 'ref' bytes '{v}'"),
                "change parameter mode to 'mut' or 'mv' to write into this buffer",
            );
        }
        let dst_off_ty = self.check_expr(dst_off, Some(Type::I64), func, span, env, false);
        self.expect_type(dst_off_ty, &Type::I64, func, span, "copy_bytes dst_off");
        let src_ty = self.check_expr(src, Some(Type::Bytes), func, span, env, false);
        self.expect_type(src_ty, &Type::Bytes, func, span, "copy_bytes src");
        let src_off_ty = self.check_expr(src_off, Some(Type::I64), func, span, env, false);
        self.expect_type(src_off_ty, &Type::I64, func, span, "copy_bytes src_off");
        let cnt_ty = self.check_expr(count, Some(Type::I64), func, span, env, false);
        self.expect_type(cnt_ty, &Type::I64, func, span, "copy_bytes count");
    }

    pub(crate) fn check_set_field_stmt(
        &mut self,
        target: &Expr,
        field: &str,
        value: &Expr,
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) {
        let tgt_ty = self.check_expr(target, None, func, span, env, false);
        if let Expr::Var(v) = target
            && env.get(v).is_some_and(|b| !b.can_mutate_buf)
        {
            self.error(
                "E0202",
                &func.name,
                span,
                format!("cannot mutate field '{field}' on shared 'ref' struct '{v}'"),
                "change parameter mode to 'mut' or 'mv' to mutate struct fields",
            );
        }
        let expected_field_ty = self.resolve_struct_field(tgt_ty, field, func, span);
        let val_ty = self.check_expr(value, expected_field_ty.clone(), func, span, env, false);
        if let Some(exp) = expected_field_ty {
            self.expect_type(
                val_ty,
                &exp,
                func,
                span,
                &format!("set_field '{field}' value"),
            );
        }
    }

    pub(crate) fn check_new_struct(
        &mut self,
        name: &str,
        args: &[Expr],
        func: &Function,
        span: Span,
        pure_only: bool,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        if pure_only {
            self.error(
                "E0302",
                &func.name,
                span,
                format!("cannot allocate struct '{name}' inside a pure contract"),
                "contracts (req/ens/inv/assert) must be pure",
            );
        }
        if !func.effects.contains(&Effect::Alloc) {
            self.error(
                "E0301",
                &func.name,
                span,
                format!("missing capability 'alloc' required by (new {name} ...)"),
                &format!("add 'alloc' to ({} ... (eff ...))", func.name),
            );
        }
        let Some(fields) = self.structs.get(name).map(|s| s.fields.clone()) else {
            self.error(
                "E0106",
                &func.name,
                span,
                format!("unknown struct type '{name}'"),
                "declare `(struct Name (field ...))` at module scope",
            );
            for a in args {
                let _ = self.check_expr(a, None, func, span, env, pure_only);
            }
            return None;
        };
        if args.len() != fields.len() {
            self.error(
                "E0105",
                &func.name,
                span,
                format!(
                    "struct '{name}' expects {} field(s), got {}",
                    fields.len(),
                    args.len()
                ),
                "pass one initializer per struct field in declaration order",
            );
        }
        for (arg, (fname, fty)) in args.iter().zip(fields.iter()) {
            let actual = self.check_expr(arg, Some(fty.clone()), func, span, env, pure_only);
            self.expect_type(
                actual,
                fty,
                func,
                span,
                &format!("field '{fname}' of '{name}'"),
            );
        }
        Some(Type::Named(name.to_owned()))
    }

    pub(crate) fn check_get_field(
        &mut self,
        target: &Expr,
        field: &str,
        func: &Function,
        span: Span,
        pure_only: bool,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        let tgt_ty = self.check_expr(target, None, func, span, env, pure_only);
        self.resolve_struct_field(tgt_ty, field, func, span)
    }

    fn resolve_struct_field(
        &mut self,
        tgt_ty: Option<Type>,
        field: &str,
        func: &Function,
        span: Span,
    ) -> Option<Type> {
        let got = tgt_ty?;
        let Type::Named(sname) = got else {
            self.error(
                "E0102",
                &func.name,
                span,
                format!("field '{field}' access requires a struct value, got '{got}'"),
                "apply (get ...) / (set_field ...) only to struct values",
            );
            return None;
        };
        let Some(sig) = self.structs.get(&sname) else {
            self.error(
                "E0106",
                &func.name,
                span,
                format!("unknown struct type '{sname}'"),
                "declare `(struct Name (field ...))` at module scope",
            );
            return None;
        };
        if let Some((_, fty)) = sig.fields.iter().find(|(n, _)| n == field) {
            Some(fty.clone())
        } else {
            self.error(
                "E0107",
                &func.name,
                span,
                format!("struct '{sname}' has no field named '{field}'"),
                "check the field names declared in `(struct ...)`",
            );
            None
        }
    }
}
