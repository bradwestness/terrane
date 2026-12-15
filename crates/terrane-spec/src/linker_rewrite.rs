//! Pure IR rewriting and callee collection helpers for cross-plate linking.

use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{ConstVal, Expr, Function, MatchArm, MatchPattern, Param, Stmt, Type};

struct RewriteCtx<'a> {
    ns: &'a str,
    smap: &'a BTreeMap<String, String>,
    consts: &'a BTreeMap<String, ConstVal>,
}

/// Mangles a dependency struct name into a unique `PascalCase` identifier.
pub(crate) fn mangle_struct_name(ns: &str, name: &str) -> String {
    let prefix: String = ns
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("Dep_{prefix}__{name}")
}

/// Rewrites a dependency function's name, intra-module calls, struct/enum references, and constants.
pub(crate) fn rewrite_dep_function(
    func: &Function,
    ns: &str,
    struct_map: &BTreeMap<String, String>,
    consts: &BTreeMap<String, ConstVal>,
) -> Function {
    let ctx = RewriteCtx {
        ns,
        smap: struct_map,
        consts,
    };
    let mut shadowed: BTreeSet<String> = func.params.iter().map(|p| p.name.clone()).collect();
    let requires = func
        .requires
        .iter()
        .map(|e| rewrite_expr(e, &ctx, &shadowed))
        .collect();
    let mut ens_shadowed = shadowed.clone();
    ens_shadowed.insert("result".to_owned());
    let ensures = func
        .ensures
        .iter()
        .map(|e| rewrite_expr(e, &ctx, &ens_shadowed))
        .collect();
    let body = rewrite_block(&func.body, &ctx, &mut shadowed);
    Function {
        name: format!("{ns}::{}", func.name),
        params: func
            .params
            .iter()
            .map(|p| Param {
                mode: p.mode,
                name: p.name.clone(),
                ty: rewrite_type(&p.ty, struct_map),
            })
            .collect(),
        effects: func.effects.clone(),
        requires,
        ensures,
        ret: rewrite_type(&func.ret, struct_map),
        body,
        span: func.span,
    }
}

fn rewrite_block(
    stmts: &[Stmt],
    ctx: &RewriteCtx<'_>,
    shadowed: &mut BTreeSet<String>,
) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(stmts.len());
    for s in stmts {
        out.push(rewrite_stmt(s, ctx, shadowed));
        match s {
            Stmt::Let { name, .. } | Stmt::LetMut { name, .. } => {
                shadowed.insert(name.clone());
            }
            Stmt::Join {
                lhs_name, rhs_name, ..
            } => {
                shadowed.insert(lhs_name.clone());
                shadowed.insert(rhs_name.clone());
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn rewrite_type(ty: &Type, struct_map: &BTreeMap<String, String>) -> Type {
    match ty {
        Type::Named(name) => Type::Named(
            struct_map
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.clone()),
        ),
        other => other.clone(),
    }
}

fn rewrite_stmt(stmt: &Stmt, ctx: &RewriteCtx<'_>, shadowed: &BTreeSet<String>) -> Stmt {
    let re = |e: &Expr| rewrite_expr(e, ctx, shadowed);
    let rb = |list: &[Stmt]| {
        let mut inner = shadowed.clone();
        rewrite_block(list, ctx, &mut inner)
    };
    match stmt {
        Stmt::Let { name, value, span } => Stmt::Let {
            name: name.clone(),
            value: re(value),
            span: *span,
        },
        Stmt::LetMut { name, value, span } => Stmt::LetMut {
            name: name.clone(),
            value: re(value),
            span: *span,
        },
        Stmt::Set { name, value, span } => Stmt::Set {
            name: name.clone(),
            value: re(value),
            span: *span,
        },
        Stmt::Store { .. }
        | Stmt::StoreU8 { .. }
        | Stmt::CopyBytes { .. }
        | Stmt::SetField { .. } => rewrite_mem_stmt(stmt, ctx, shadowed),
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            span,
        } => Stmt::If {
            cond: re(cond),
            then_branch: rb(then_branch),
            else_branch: rb(else_branch),
            span: *span,
        },
        Stmt::Match {
            scrutinee,
            arms,
            span,
        } => Stmt::Match {
            scrutinee: re(scrutinee),
            arms: arms
                .iter()
                .map(|a| rewrite_match_arm(a, ctx, shadowed))
                .collect(),
            span: *span,
        },
        Stmt::While {
            invariants,
            decreases,
            cond,
            body,
            span,
        } => Stmt::While {
            invariants: invariants.iter().map(&re).collect(),
            decreases: decreases.as_ref().map(&re),
            cond: re(cond),
            body: rb(body),
            span: *span,
        },
        Stmt::Assert { pred, span } => Stmt::Assert {
            pred: re(pred),
            span: *span,
        },
        Stmt::Expr { expr, span } => Stmt::Expr {
            expr: re(expr),
            span: *span,
        },
        Stmt::Ret { value, span } => Stmt::Ret {
            value: re(value),
            span: *span,
        },
        Stmt::Break { span } => Stmt::Break { span: *span },
        Stmt::Continue { span } => Stmt::Continue { span: *span },
        Stmt::Scope { body, span } => Stmt::Scope {
            body: rb(body),
            span: *span,
        },
        Stmt::Join {
            lhs_name,
            lhs_expr,
            rhs_name,
            rhs_expr,
            span,
        } => Stmt::Join {
            lhs_name: lhs_name.clone(),
            lhs_expr: re(lhs_expr),
            rhs_name: rhs_name.clone(),
            rhs_expr: re(rhs_expr),
            span: *span,
        },
    }
}

fn rewrite_match_arm(
    arm: &MatchArm,
    ctx: &RewriteCtx<'_>,
    shadowed: &BTreeSet<String>,
) -> MatchArm {
    let mut inner = shadowed.clone();
    if let MatchPattern::Variant { bindings, .. } = &arm.pattern {
        for b in bindings {
            if b != "_" {
                inner.insert(b.clone());
            }
        }
    }
    MatchArm {
        pattern: arm.pattern.clone(),
        body: rewrite_block(&arm.body, ctx, &mut inner),
        span: arm.span,
    }
}

fn rewrite_mem_stmt(stmt: &Stmt, ctx: &RewriteCtx<'_>, shadowed: &BTreeSet<String>) -> Stmt {
    let re = |e: &Expr| rewrite_expr(e, ctx, shadowed);
    match stmt {
        Stmt::Store {
            buf,
            index,
            value,
            span,
        } => Stmt::Store {
            buf: re(buf),
            index: re(index),
            value: re(value),
            span: *span,
        },
        Stmt::StoreU8 {
            buf,
            index,
            value,
            span,
        } => Stmt::StoreU8 {
            buf: re(buf),
            index: re(index),
            value: re(value),
            span: *span,
        },
        Stmt::CopyBytes {
            dst,
            dst_off,
            src,
            src_off,
            count,
            span,
        } => Stmt::CopyBytes {
            dst: re(dst),
            dst_off: re(dst_off),
            src: re(src),
            src_off: re(src_off),
            count: re(count),
            span: *span,
        },
        Stmt::SetField {
            target,
            field,
            value,
            span,
        } => Stmt::SetField {
            target: re(target),
            field: field.clone(),
            value: re(value),
            span: *span,
        },
        _ => unreachable!(),
    }
}

fn rewrite_expr(expr: &Expr, ctx: &RewriteCtx<'_>, shadowed: &BTreeSet<String>) -> Expr {
    let re = |e: &Expr| rewrite_expr(e, ctx, shadowed);
    match expr {
        Expr::Var(name) => {
            if !shadowed.contains(name)
                && let Some(cval) = ctx.consts.get(name)
            {
                return cval.to_expr();
            }
            Expr::Var(name.clone())
        }
        Expr::Unary { op, arg } => Expr::Unary {
            op: *op,
            arg: Box::new(re(arg)),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(re(lhs)),
            rhs: Box::new(re(rhs)),
        },
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => Expr::Select {
            cond: Box::new(re(cond)),
            then_val: Box::new(re(then_val)),
            else_val: Box::new(re(else_val)),
        },
        Expr::Call { callee, args } => Expr::Call {
            callee: if callee.contains("::") {
                callee.clone()
            } else {
                format!("{}::{callee}", ctx.ns)
            },
            args: args.iter().map(re).collect(),
        },
        Expr::Host { op, args } => Expr::Host {
            op: *op,
            args: args.iter().map(re).collect(),
        },
        Expr::Alloc { count } => Expr::Alloc {
            count: Box::new(re(count)),
        },
        Expr::AllocBytes { count } => Expr::AllocBytes {
            count: Box::new(re(count)),
        },
        Expr::Load { buf, index } => Expr::Load {
            buf: Box::new(re(buf)),
            index: Box::new(re(index)),
        },
        Expr::LoadU8 { buf, index } => Expr::LoadU8 {
            buf: Box::new(re(buf)),
            index: Box::new(re(index)),
        },
        Expr::BufLen { buf } => Expr::BufLen {
            buf: Box::new(re(buf)),
        },
        Expr::NewStruct { .. }
        | Expr::GetField { .. }
        | Expr::MakeEnum { .. }
        | Expr::IsVariant { .. }
        | Expr::EnumTag { .. }
        | Expr::ForAll { .. } => rewrite_adt_or_quantifier(expr, ctx, shadowed),
        Expr::Race { lhs, rhs } => Expr::Race {
            lhs: Box::new(re(lhs)),
            rhs: Box::new(re(rhs)),
        },
        other => other.clone(),
    }
}

fn rewrite_adt_or_quantifier(
    expr: &Expr,
    ctx: &RewriteCtx<'_>,
    shadowed: &BTreeSet<String>,
) -> Expr {
    let re = |e: &Expr| rewrite_expr(e, ctx, shadowed);
    match expr {
        Expr::NewStruct { name, args } => Expr::NewStruct {
            name: ctx.smap.get(name).cloned().unwrap_or_else(|| name.clone()),
            args: args.iter().map(re).collect(),
        },
        Expr::GetField { target, field } => Expr::GetField {
            target: Box::new(re(target)),
            field: field.clone(),
        },
        Expr::MakeEnum {
            enum_name,
            variant,
            args,
        } => Expr::MakeEnum {
            enum_name: ctx
                .smap
                .get(enum_name)
                .cloned()
                .unwrap_or_else(|| enum_name.clone()),
            variant: variant.clone(),
            args: args.iter().map(re).collect(),
        },
        Expr::IsVariant { target, variant } => Expr::IsVariant {
            target: Box::new(re(target)),
            variant: variant.clone(),
        },
        Expr::EnumTag { target } => Expr::EnumTag {
            target: Box::new(re(target)),
        },
        Expr::ForAll { var, lo, hi, body } => {
            let mut inner_shadowed = shadowed.clone();
            inner_shadowed.insert(var.clone());
            Expr::ForAll {
                var: var.clone(),
                lo: Box::new(re(lo)),
                hi: Box::new(re(hi)),
                body: Box::new(rewrite_expr(body, ctx, &inner_shadowed)),
            }
        }
        _ => unreachable!(),
    }
}
