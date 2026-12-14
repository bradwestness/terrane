//! Static type, capability, ownership, and exhaustiveness checking for tagged `enum`s and `match`.

use crate::checker::{Binding, Checker, StructSig};
use crate::diag::{Diagnostic, Severity};
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Effect, Expr, Function, MatchArm, MatchPattern, Module, Span, Type};

pub(crate) struct EnumSig {
    pub(crate) variants: Vec<(String, Vec<Type>)>,
    pub(crate) has_payload: bool,
}

pub(crate) fn collect_enums(
    module: &Module,
    structs: &BTreeMap<String, StructSig>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<String, EnumSig> {
    let mut enums = BTreeMap::new();
    for en in &module.enums {
        if structs.contains_key(&en.name) || enums.contains_key(&en.name) {
            diagnostics.push(Diagnostic {
                code: "E0002".to_owned(),
                severity: Severity::Error,
                function: en.name.clone(),
                span: en.span,
                message: format!("duplicate type definition '{}'", en.name),
                help: "give every struct and enum a distinct PascalCase name".to_owned(),
            });
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut variants = Vec::with_capacity(en.variants.len());
        for v in &en.variants {
            if !seen.insert(v.name.clone()) {
                diagnostics.push(Diagnostic {
                    code: "E0003".to_owned(),
                    severity: Severity::Error,
                    function: en.name.clone(),
                    span: en.span,
                    message: format!("duplicate variant '{}' in enum '{}'", v.name, en.name),
                    help: "give every enum variant a distinct name".to_owned(),
                });
                continue;
            }
            variants.push((v.name.clone(), v.fields.clone()));
        }
        let has_payload = en.has_payload();
        enums.insert(
            en.name.clone(),
            EnumSig {
                variants,
                has_payload,
            },
        );
    }
    enums
}

impl Checker {
    pub(crate) fn validate_enum_defs(&mut self, module: &Module) {
        for en in &module.enums {
            for v in &en.variants {
                for fty in &v.fields {
                    self.check_type_exists(fty, &en.name, en.span);
                    if *fty == Type::Unit {
                        self.error(
                            "E0102",
                            &en.name,
                            en.span,
                            format!(
                                "variant '{}::{}' cannot have 'unit' payload field",
                                en.name, v.name
                            ),
                            "omit payload types for unit variants",
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn is_resource_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Buf | Type::Bytes => true,
            Type::Named(name) => self.enums.get(name).is_none_or(|e| e.has_payload),
            Type::I32 | Type::I64 | Type::F64 | Type::Bool | Type::Unit => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_make_enum(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &[Expr],
        func: &Function,
        span: Span,
        pure_only: bool,
        env: &mut BTreeMap<String, Binding>,
    ) -> Option<Type> {
        let Some((has_payload, v_fields)) = self.enums.get(enum_name).map(|e| {
            let fields = e
                .variants
                .iter()
                .find(|(vn, _)| vn == variant)
                .map(|(_, f)| f.clone());
            (e.has_payload, fields)
        }) else {
            self.error(
                "E0106",
                &func.name,
                span,
                format!("unknown enum type '{enum_name}'"),
                "declare `(enum Name (variant ...))` at module scope",
            );
            for a in args {
                let _ = self.check_expr(a, None, func, span, env, pure_only);
            }
            return None;
        };

        if has_payload {
            if pure_only {
                self.error(
                    "E0302",
                    &func.name,
                    span,
                    format!("cannot allocate payload enum '{enum_name}' inside a pure contract"),
                    "contracts (req/ens/inv/assert) must be pure",
                );
            } else if !func.effects.contains(&Effect::Alloc) {
                self.error(
                    "E0301",
                    &func.name,
                    span,
                    format!(
                        "missing capability 'alloc' required by (make {enum_name} {variant} ...)"
                    ),
                    &format!("add 'alloc' to ({} ... (eff ...))", func.name),
                );
            }
        }

        let Some(fields) = v_fields else {
            self.error(
                "E0108",
                &func.name,
                span,
                format!("enum '{enum_name}' has no variant named '{variant}'"),
                "check the variant names declared in `(enum ...)`",
            );
            for a in args {
                let _ = self.check_expr(a, None, func, span, env, pure_only);
            }
            return Some(Type::Named(enum_name.to_owned()));
        };

        if args.len() != fields.len() {
            self.error(
                "E0105",
                &func.name,
                span,
                format!(
                    "variant '{enum_name}::{variant}' expects {} payload arg(s), got {}",
                    fields.len(),
                    args.len()
                ),
                "match the variant's declared payload arity",
            );
        }
        for (i, (arg, fty)) in args.iter().zip(fields.iter()).enumerate() {
            let actual = self.check_expr(arg, Some(fty.clone()), func, span, env, pure_only);
            self.expect_type(
                actual,
                fty,
                func,
                span,
                &format!("payload {i} of '{enum_name}::{variant}'"),
            );
        }
        Some(Type::Named(enum_name.to_owned()))
    }

    pub(crate) fn check_is_variant(
        &mut self,
        target: &Expr,
        variant: &str,
        func: &Function,
        span: Span,
        pure_only: bool,
        env: &mut BTreeMap<String, Binding>,
    ) -> Type {
        let tgt_ty = self.check_expr(target, None, func, span, env, pure_only);
        if let Some(ename) = self.require_enum_type(tgt_ty, "(is ...)", func, span)
            && let Some(esig) = self.enums.get(&ename)
            && !esig.variants.iter().any(|(vn, _)| vn == variant)
        {
            self.error(
                "E0108",
                &func.name,
                span,
                format!("enum '{ename}' has no variant named '{variant}'"),
                "check the variant names declared in `(enum ...)`",
            );
        }
        Type::Bool
    }

    pub(crate) fn check_enum_tag(
        &mut self,
        target: &Expr,
        func: &Function,
        span: Span,
        pure_only: bool,
        env: &mut BTreeMap<String, Binding>,
    ) -> Type {
        let tgt_ty = self.check_expr(target, None, func, span, env, pure_only);
        let _ = self.require_enum_type(tgt_ty, "(tag ...)", func, span);
        Type::I64
    }

    pub(crate) fn check_match_stmt(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        span: Span,
        func: &Function,
        env: &mut BTreeMap<String, Binding>,
    ) -> bool {
        let scrut_ty = self.check_expr(scrutinee, None, func, span, env, false);
        let scrut_can_mutate = match scrutinee {
            Expr::Var(v) => env.get(v).is_none_or(|b| b.can_mutate_buf),
            _ => true,
        };
        let Some(ename) = self.require_enum_type(scrut_ty, "match scrutinee", func, span) else {
            for arm in arms {
                let mut arm_env = env.clone();
                let _ = self.check_block(&arm.body, func, &mut arm_env);
            }
            return false;
        };
        let variants: Vec<(String, Vec<Type>)> = self
            .enums
            .get(&ename)
            .map_or_default(|e| e.variants.clone());

        let mut covered = BTreeSet::new();
        let mut has_wildcard = false;
        let mut all_arms_return = !arms.is_empty();
        let mut moved_in_any = BTreeSet::new();

        for arm in arms {
            if has_wildcard {
                self.error(
                    "E0113",
                    &func.name,
                    arm.span,
                    "unreachable match arm after wildcard '_'".to_owned(),
                    "remove unreachable arms or place `(case _ ...)` last",
                );
            }
            let mut arm_env = env.clone();
            match &arm.pattern {
                MatchPattern::Wildcard => {
                    if covered.len() == variants.len() && !has_wildcard {
                        self.error(
                            "E0114",
                            &func.name,
                            arm.span,
                            format!("redundant wildcard '_' arm: all variants of '{ename}' are already covered"),
                            "remove the unreachable `(case _ ...)` arm",
                        );
                    }
                    has_wildcard = true;
                }
                MatchPattern::Variant { variant, bindings } => {
                    self.bind_variant_pattern(
                        (&ename, variant, bindings),
                        &variants,
                        &mut covered,
                        scrut_can_mutate,
                        arm.span,
                        func,
                        &mut arm_env,
                    );
                }
            }

            let arm_ret = self.check_block(&arm.body, func, &mut arm_env);
            if !arm_ret {
                all_arms_return = false;
                for name in env.keys() {
                    if arm_env.get(name).is_some_and(|b| b.moved) {
                        moved_in_any.insert(name.clone());
                    }
                }
            }
        }

        if !has_wildcard && covered.len() < variants.len() {
            let missing: Vec<&str> = variants
                .iter()
                .filter(|(vn, _)| !covered.contains(vn))
                .map(|(vn, _)| vn.as_str())
                .collect();
            self.error(
                "E0111",
                &func.name,
                span,
                format!(
                    "non-exhaustive match on enum '{ename}': missing variant(s): {}",
                    missing.join(", ")
                ),
                "handle every variant explicitly or add a final `(case _ ...)` arm",
            );
        }

        for name in moved_in_any {
            if let Some(binding) = env.get_mut(&name) {
                binding.moved = true;
            }
        }
        all_arms_return
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_variant_pattern(
        &mut self,
        pat: (&str, &str, &[String]),
        variants: &[(String, Vec<Type>)],
        covered: &mut BTreeSet<String>,
        scrut_can_mutate: bool,
        span: Span,
        func: &Function,
        arm_env: &mut BTreeMap<String, Binding>,
    ) {
        let (ename, variant, bindings) = pat;
        let Some((_, field_tys)) = variants.iter().find(|(vn, _)| vn == variant) else {
            self.error(
                "E0108",
                &func.name,
                span,
                format!("enum '{ename}' has no variant named '{variant}'"),
                "use a valid variant declared in `(enum ...)`",
            );
            return;
        };
        if !covered.insert(variant.to_owned()) {
            self.error(
                "E0112",
                &func.name,
                span,
                format!("duplicate match arm for variant '{ename}::{variant}'"),
                "remove the duplicate `(case ...)` arm",
            );
        }
        if bindings.len() != field_tys.len() {
            self.error(
                "E0105",
                &func.name,
                span,
                format!(
                    "pattern '{ename}::{variant}' expects {} binding(s), got {}",
                    field_tys.len(),
                    bindings.len()
                ),
                "match the variant's payload arity (use '_' to ignore a field)",
            );
        }
        let mut seen_binds = BTreeSet::new();
        for (bname, fty) in bindings.iter().zip(field_tys.iter()) {
            if bname == "_" {
                continue;
            }
            if !seen_binds.insert(bname.clone()) {
                self.error(
                    "E0002",
                    &func.name,
                    span,
                    format!("duplicate binding '{bname}' in pattern '{variant}'"),
                    "use distinct binding names in each match pattern",
                );
            }
            arm_env.insert(
                bname.clone(),
                Binding {
                    ty: fty.clone(),
                    mutable: false,
                    can_mutate_buf: scrut_can_mutate,
                    moved: false,
                },
            );
        }
    }

    fn require_enum_type(
        &mut self,
        tgt_ty: Option<Type>,
        ctx: &str,
        func: &Function,
        span: Span,
    ) -> Option<String> {
        let got = tgt_ty?;
        let Type::Named(ename) = got else {
            self.error(
                "E0102",
                &func.name,
                span,
                format!("{ctx} requires an enum value, got '{got}'"),
                "pass a value whose type is declared with `(enum ...)`",
            );
            return None;
        };
        if !self.enums.contains_key(&ename) {
            self.error(
                "E0102",
                &func.name,
                span,
                format!("{ctx} requires an enum type, but '{ename}' is not an enum"),
                "declare `(enum Name (variant ...))` at module scope",
            );
            return None;
        }
        Some(ename)
    }
}
