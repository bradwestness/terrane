//! Property oracle evaluation, deterministic range sampling (backed by
//! `compiler/bootstrap/spec_values.wasm`), and AST variable substitution.

use std::collections::BTreeMap;
use terrane_ir::{Expr, format_expr};
use terrane_wasm::{eval_oracle_sexpr_self_hosted, sample_range_self_hosted};

pub(crate) fn eval_i64(expr: &Expr, var: Option<(&str, i64)>) -> Result<i64, String> {
    let (var_name, var_val) = var.unwrap_or(("", 0));
    let sexpr = format_expr(expr);
    eval_oracle_sexpr_self_hosted(&sexpr, var_name, var_val)
        .map_err(|e| format!("self-hosted property oracle failed: {e}"))?
}

/// Renames parameter references in `expr` according to `renames` (so spec contracts map cleanly
/// onto implementation parameter names).
pub(crate) fn subst_vars(expr: &Expr, renames: &BTreeMap<String, String>) -> Expr {
    match expr {
        Expr::Var(name) => Expr::Var(renames.get(name).cloned().unwrap_or_else(|| name.clone())),
        Expr::Unary { op, arg } => Expr::Unary {
            op: *op,
            arg: Box::new(subst_vars(arg, renames)),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(subst_vars(lhs, renames)),
            rhs: Box::new(subst_vars(rhs, renames)),
        },
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => Expr::Select {
            cond: Box::new(subst_vars(cond, renames)),
            then_val: Box::new(subst_vars(then_val, renames)),
            else_val: Box::new(subst_vars(else_val, renames)),
        },
        Expr::Call { callee, args } => Expr::Call {
            callee: callee.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::Host { op, args } => Expr::Host {
            op: *op,
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::Alloc { count } => Expr::Alloc {
            count: Box::new(subst_vars(count, renames)),
        },
        Expr::AllocBytes { count } => Expr::AllocBytes {
            count: Box::new(subst_vars(count, renames)),
        },
        Expr::Load { buf, index } => Expr::Load {
            buf: Box::new(subst_vars(buf, renames)),
            index: Box::new(subst_vars(index, renames)),
        },
        Expr::LoadU8 { buf, index } => Expr::LoadU8 {
            buf: Box::new(subst_vars(buf, renames)),
            index: Box::new(subst_vars(index, renames)),
        },
        Expr::BufLen { buf } => Expr::BufLen {
            buf: Box::new(subst_vars(buf, renames)),
        },
        Expr::NewStruct { name, args } => Expr::NewStruct {
            name: name.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::GetField { target, field } => Expr::GetField {
            target: Box::new(subst_vars(target, renames)),
            field: field.clone(),
        },
        Expr::MakeEnum {
            enum_name,
            variant,
            args,
        } => Expr::MakeEnum {
            enum_name: enum_name.clone(),
            variant: variant.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::IsVariant { target, variant } => Expr::IsVariant {
            target: Box::new(subst_vars(target, renames)),
            variant: variant.clone(),
        },
        Expr::EnumTag { target } => Expr::EnumTag {
            target: Box::new(subst_vars(target, renames)),
        },
        Expr::ForAll { var, lo, hi, body } => {
            let mut inner = renames.clone();
            inner.remove(var.as_str());
            Expr::ForAll {
                var: var.clone(),
                lo: Box::new(subst_vars(lo, renames)),
                hi: Box::new(subst_vars(hi, renames)),
                body: Box::new(subst_vars(body, &inner)),
            }
        }
        literal => literal.clone(),
    }
}

pub(crate) fn sample_range(lo: i64, hi: i64, count: u32, seed: u64) -> Result<Vec<i64>, String> {
    sample_range_self_hosted(lo, hi, count, seed)
        .map_err(|e| format!("self-hosted range sampler failed: {e}"))
}
