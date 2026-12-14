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
                .map(|a| {
                    let mut inner = shadowed.clone();
                    if let MatchPattern::Variant { bindings, .. } = &a.pattern {
                        for b in bindings {
                            if b != "_" {
                                inner.insert(b.clone());
                            }
                        }
                    }
                    MatchArm {
                        pattern: a.pattern.clone(),
                        body: rewrite_block(&a.body, ctx, &mut inner),
                        span: a.span,
                    }
                })
                .collect(),
            span: *span,
        },
        Stmt::While {
            invariants,
            cond,
            body,
            span,
        } => Stmt::While {
            invariants: invariants.iter().map(&re).collect(),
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
        other => other.clone(),
    }
}

/// Collects all callee names referenced anywhere in `func`'s contracts or body.
pub(crate) fn collect_fn_callees(func: &Function) -> Vec<String> {
    let mut out = Vec::new();
    for e in func.requires.iter().chain(&func.ensures) {
        collect_expr_callees(e, &mut out);
    }
    for s in &func.body {
        collect_stmt_callees(s, &mut out);
    }
    out
}

fn collect_stmt_callees(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::Let { value, .. }
        | Stmt::LetMut { value, .. }
        | Stmt::Set { value, .. }
        | Stmt::Ret { value, .. } => collect_expr_callees(value, out),
        Stmt::Store {
            buf, index, value, ..
        }
        | Stmt::StoreU8 {
            buf, index, value, ..
        } => {
            collect_expr_callees(buf, out);
            collect_expr_callees(index, out);
            collect_expr_callees(value, out);
        }
        Stmt::CopyBytes {
            dst,
            dst_off,
            src,
            src_off,
            count,
            ..
        } => {
            collect_expr_callees(dst, out);
            collect_expr_callees(dst_off, out);
            collect_expr_callees(src, out);
            collect_expr_callees(src_off, out);
            collect_expr_callees(count, out);
        }
        Stmt::SetField { target, value, .. } => {
            collect_expr_callees(target, out);
            collect_expr_callees(value, out);
        }
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            collect_expr_callees(cond, out);
            for s in then_branch.iter().chain(else_branch) {
                collect_stmt_callees(s, out);
            }
        }
        Stmt::Match {
            scrutinee, arms, ..
        } => {
            collect_expr_callees(scrutinee, out);
            for arm in arms {
                for s in &arm.body {
                    collect_stmt_callees(s, out);
                }
            }
        }
        Stmt::While {
            invariants,
            cond,
            body,
            ..
        } => {
            for e in invariants {
                collect_expr_callees(e, out);
            }
            collect_expr_callees(cond, out);
            for s in body {
                collect_stmt_callees(s, out);
            }
        }
        Stmt::Assert { pred, .. } => collect_expr_callees(pred, out),
        Stmt::Expr { expr, .. } => collect_expr_callees(expr, out),
        Stmt::Break { .. } | Stmt::Continue { .. } => {}
    }
}

fn collect_expr_callees(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Call { callee, args } => {
            out.push(callee.clone());
            for a in args {
                collect_expr_callees(a, out);
            }
        }
        Expr::Unary { arg, .. }
        | Expr::Alloc { count: arg }
        | Expr::AllocBytes { count: arg }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. }
        | Expr::IsVariant { target: arg, .. }
        | Expr::EnumTag { target: arg } => collect_expr_callees(arg, out),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Load {
            buf: lhs,
            index: rhs,
        }
        | Expr::LoadU8 {
            buf: lhs,
            index: rhs,
        } => {
            collect_expr_callees(lhs, out);
            collect_expr_callees(rhs, out);
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => {
            collect_expr_callees(cond, out);
            collect_expr_callees(then_val, out);
            collect_expr_callees(else_val, out);
        }
        Expr::Host { args, .. } | Expr::NewStruct { args, .. } | Expr::MakeEnum { args, .. } => {
            for a in args {
                collect_expr_callees(a, out);
            }
        }
        _ => {}
    }
}
