//! Call-graph callee collection helpers for cross-plate linking and tree-shaking.

use terrane_ir::{Expr, Function, Stmt};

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
            decreases,
            cond,
            body,
            ..
        } => {
            for e in invariants {
                collect_expr_callees(e, out);
            }
            if let Some(dec) = decreases {
                collect_expr_callees(dec, out);
            }
            collect_expr_callees(cond, out);
            for s in body {
                collect_stmt_callees(s, out);
            }
        }
        Stmt::Scope { body, .. } => {
            for s in body {
                collect_stmt_callees(s, out);
            }
        }
        Stmt::Join {
            lhs_expr, rhs_expr, ..
        } => {
            collect_expr_callees(lhs_expr, out);
            collect_expr_callees(rhs_expr, out);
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
        | Expr::Race { lhs, rhs }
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
        Expr::ForAll { lo, hi, body, .. } => {
            collect_expr_callees(lo, out);
            collect_expr_callees(hi, out);
            collect_expr_callees(body, out);
        }
        Expr::Host { args, .. } | Expr::NewStruct { args, .. } | Expr::MakeEnum { args, .. } => {
            for a in args {
                collect_expr_callees(a, out);
            }
        }
        _ => {}
    }
}
