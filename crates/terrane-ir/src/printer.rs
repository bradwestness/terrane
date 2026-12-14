//! Deterministic canonical formatter for Terrane IR.
//!
//! Two semantically identical functions (regardless of whitespace, formatting, or
//! comments) always format to the exact same byte string and produce the exact
//! same BLAKE3 content hash.

use crate::ast::{Expr, Function, Module, Stmt};
use std::fmt::Write;

/// Formats a module into its canonical S-expression representation.
#[must_use]
pub fn format_module(module: &Module) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "(module {}", module.name);
    for func in &module.functions {
        for line in format_function(func).lines() {
            let _ = writeln!(out, "  {line}");
        }
    }
    out.push(')');
    out
}

/// Formats a single function into its canonical S-expression representation.
#[must_use]
pub fn format_function(func: &Function) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "(fn {}", func.name);

    out.push_str("  (params");
    for p in &func.params {
        let _ = write!(out, " ({} {} {})", p.mode, p.name, p.ty);
    }
    out.push_str(")\n");

    out.push_str("  (eff");
    for eff in &func.effects {
        let _ = write!(out, " {eff}");
    }
    out.push_str(")\n");

    for req in &func.requires {
        let _ = writeln!(out, "  (req {})", format_expr(req));
    }
    for ens in &func.ensures {
        let _ = writeln!(out, "  (ens {})", format_expr(ens));
    }
    let _ = writeln!(out, "  (ret {})", func.ret);

    out.push_str("  (body\n");
    for stmt in &func.body {
        write_stmt(&mut out, stmt, 4);
    }
    out.push_str("  ))");
    out
}

/// Formats an expression into canonical prefix notation.
#[must_use]
pub fn format_expr(expr: &Expr) -> String {
    match expr {
        Expr::Int(v) => v.to_string(),
        Expr::Int32(v) => format!("(i32 {v})"),
        Expr::Float(v) => {
            if v.fract() == 0.0 && v.is_finite() {
                format!("{v:.1}")
            } else {
                v.to_string()
            }
        }
        Expr::Bool(b) => b.to_string(),
        Expr::Unit => "unit".to_owned(),
        Expr::Str(s) => format_string_literal(s),
        Expr::Var(name) => name.clone(),
        Expr::Hole(name) => format!("(hole ?{name})"),
        Expr::Unary { op, arg } => format!("({op} {})", format_expr(arg)),
        Expr::Binary { op, lhs, rhs } => {
            format!("({op} {} {})", format_expr(lhs), format_expr(rhs))
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => format!(
            "(select {} {} {})",
            format_expr(cond),
            format_expr(then_val),
            format_expr(else_val)
        ),
        Expr::Call { callee, args } => {
            let mut s = format!("(call {callee}");
            for arg in args {
                let _ = write!(s, " {}", format_expr(arg));
            }
            s.push(')');
            s
        }
        Expr::Host { op, args } => {
            let mut s = format!("(host {op}");
            for arg in args {
                let _ = write!(s, " {}", format_expr(arg));
            }
            s.push(')');
            s
        }
        Expr::Alloc { count } => format!("(alloc {})", format_expr(count)),
        Expr::AllocBytes { count } => format!("(alloc_bytes {})", format_expr(count)),
        Expr::Load { buf, index } => format!("(load {} {})", format_expr(buf), format_expr(index)),
        Expr::LoadU8 { buf, index } => {
            format!("(load_u8 {} {})", format_expr(buf), format_expr(index))
        }
        Expr::BufLen { buf } => format!("(len {})", format_expr(buf)),
    }
}

fn write_stmt(out: &mut String, stmt: &Stmt, indent: usize) {
    let pad = " ".repeat(indent);
    match stmt {
        Stmt::Let { name, value, .. } => {
            let _ = writeln!(out, "{pad}(let {name} {})", format_expr(value));
        }
        Stmt::LetMut { name, value, .. } => {
            let _ = writeln!(out, "{pad}(let_mut {name} {})", format_expr(value));
        }
        Stmt::Set { name, value, .. } => {
            let _ = writeln!(out, "{pad}(set {name} {})", format_expr(value));
        }
        Stmt::Store {
            buf, index, value, ..
        } => {
            let _ = writeln!(
                out,
                "{pad}(store {} {} {})",
                format_expr(buf),
                format_expr(index),
                format_expr(value)
            );
        }
        Stmt::StoreU8 {
            buf, index, value, ..
        } => {
            let _ = writeln!(
                out,
                "{pad}(store_u8 {} {} {})",
                format_expr(buf),
                format_expr(index),
                format_expr(value)
            );
        }
        Stmt::Break { .. } => {
            let _ = writeln!(out, "{pad}(break)");
        }
        Stmt::Continue { .. } => {
            let _ = writeln!(out, "{pad}(continue)");
        }
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            let _ = writeln!(out, "{pad}(if {}", format_expr(cond));
            let _ = writeln!(out, "{pad}  (then");
            for s in then_branch {
                write_stmt(out, s, indent + 4);
            }
            let _ = writeln!(out, "{pad}  )");
            if !else_branch.is_empty() {
                let _ = writeln!(out, "{pad}  (else");
                for s in else_branch {
                    write_stmt(out, s, indent + 4);
                }
                let _ = writeln!(out, "{pad}  )");
            }
            let _ = writeln!(out, "{pad})");
        }
        Stmt::While {
            invariants,
            cond,
            body,
            ..
        } => {
            let _ = writeln!(out, "{pad}(while");
            for inv in invariants {
                let _ = writeln!(out, "{pad}  (inv {})", format_expr(inv));
            }
            let _ = writeln!(out, "{pad}  {}", format_expr(cond));
            for s in body {
                write_stmt(out, s, indent + 2);
            }
            let _ = writeln!(out, "{pad})");
        }
        Stmt::Assert { pred, .. } => {
            let _ = writeln!(out, "{pad}(assert {})", format_expr(pred));
        }
        Stmt::Expr { expr, .. } => {
            let _ = writeln!(out, "{pad}(do {})", format_expr(expr));
        }
        Stmt::Ret { value, .. } => {
            let _ = writeln!(out, "{pad}(ret {})", format_expr(value));
        }
    }
}

fn format_string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
