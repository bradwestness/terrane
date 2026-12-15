//! Deterministic canonical formatter for Terrane IR.
//!
//! Two semantically identical functions (regardless of whitespace, formatting, or
//! comments) always format to the exact same byte string and produce the exact
//! same BLAKE3 content hash.

use crate::ast::{ConstVal, Expr, Function, MatchArm, MatchPattern, Module, Stmt};
use std::fmt::Write;

/// Formats a module into its canonical S-expression representation.
#[must_use]
pub fn format_module(module: &Module) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "(module {}", module.name);
    for st in &module.structs {
        let _ = write!(out, "  (struct {}", st.name);
        for f in &st.fields {
            let _ = write!(out, " (field {} {})", f.name, f.ty);
        }
        out.push_str(")\n");
    }
    for en in &module.enums {
        let _ = write!(out, "  (enum {}", en.name);
        for v in &en.variants {
            let _ = write!(out, " (variant {}", v.name);
            for ty in &v.fields {
                let _ = write!(out, " {ty}");
            }
            out.push(')');
        }
        out.push_str(")\n");
    }
    for c in &module.consts {
        let val_str = match &c.value {
            ConstVal::I64(v) => v.to_string(),
            ConstVal::I32(v) => v.to_string(),
            ConstVal::F64(v) => {
                if v.fract() == 0.0 && v.is_finite() {
                    format!("{v:.1}")
                } else {
                    v.to_string()
                }
            }
            ConstVal::Bool(b) => b.to_string(),
            ConstVal::Bytes(s) => format_string_literal(s),
        };
        let _ = writeln!(out, "  (const {} {} {val_str})", c.name, c.ty);
    }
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
        Expr::ForAll { var, lo, hi, body } => format!(
            "(forall {var} {} {} {})",
            format_expr(lo),
            format_expr(hi),
            format_expr(body)
        ),
        Expr::NewStruct { name, args } => {
            let mut s = format!("(new {name}");
            for arg in args {
                let _ = write!(s, " {}", format_expr(arg));
            }
            s.push(')');
            s
        }
        Expr::GetField { target, field } => format!("(get {} {field})", format_expr(target)),
        Expr::MakeEnum {
            enum_name,
            variant,
            args,
        } => {
            let mut s = format!("(make {enum_name} {variant}");
            for arg in args {
                let _ = write!(s, " {}", format_expr(arg));
            }
            s.push(')');
            s
        }
        Expr::IsVariant { target, variant } => {
            format!("(is {} {variant})", format_expr(target))
        }
        Expr::EnumTag { target } => format!("(tag {})", format_expr(target)),
        Expr::Race { lhs, rhs } => format!("(race {} {})", format_expr(lhs), format_expr(rhs)),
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
        Stmt::Store { .. }
        | Stmt::StoreU8 { .. }
        | Stmt::CopyBytes { .. }
        | Stmt::SetField { .. } => write_mem_stmt(out, stmt, &pad),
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
        } => write_if_stmt(out, cond, then_branch, else_branch, &pad, indent),
        Stmt::Match {
            scrutinee, arms, ..
        } => write_match_stmt(out, scrutinee, arms, &pad, indent),
        Stmt::While {
            invariants,
            decreases,
            cond,
            body,
            ..
        } => write_while_stmt(
            out,
            invariants,
            decreases.as_ref(),
            cond,
            body,
            &pad,
            indent,
        ),
        Stmt::Scope { body, .. } => {
            let _ = writeln!(out, "{pad}(scope");
            for s in body {
                write_stmt(out, s, indent + 2);
            }
            let _ = writeln!(out, "{pad})");
        }
        Stmt::Join {
            lhs_name,
            lhs_expr,
            rhs_name,
            rhs_expr,
            ..
        } => {
            let _ = writeln!(
                out,
                "{pad}(join (let {lhs_name} {}) (let {rhs_name} {}))",
                format_expr(lhs_expr),
                format_expr(rhs_expr)
            );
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

fn write_mem_stmt(out: &mut String, stmt: &Stmt, pad: &str) {
    match stmt {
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
        Stmt::CopyBytes {
            dst,
            dst_off,
            src,
            src_off,
            count,
            ..
        } => {
            let _ = writeln!(
                out,
                "{pad}(copy_bytes {} {} {} {} {})",
                format_expr(dst),
                format_expr(dst_off),
                format_expr(src),
                format_expr(src_off),
                format_expr(count)
            );
        }
        Stmt::SetField {
            target,
            field,
            value,
            ..
        } => {
            let _ = writeln!(
                out,
                "{pad}(set_field {} {field} {})",
                format_expr(target),
                format_expr(value)
            );
        }
        _ => {}
    }
}

fn write_if_stmt(
    out: &mut String,
    cond: &Expr,
    then_branch: &[Stmt],
    else_branch: &[Stmt],
    pad: &str,
    indent: usize,
) {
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

fn write_match_stmt(
    out: &mut String,
    scrutinee: &Expr,
    arms: &[MatchArm],
    pad: &str,
    indent: usize,
) {
    let _ = writeln!(out, "{pad}(match {}", format_expr(scrutinee));
    for arm in arms {
        match &arm.pattern {
            MatchPattern::Wildcard => {
                let _ = writeln!(out, "{pad}  (case _");
            }
            MatchPattern::Variant { variant, bindings } => {
                let _ = write!(out, "{pad}  (case ({variant}");
                for b in bindings {
                    let _ = write!(out, " {b}");
                }
                out.push_str(")\n");
            }
        }
        for s in &arm.body {
            write_stmt(out, s, indent + 4);
        }
        let _ = writeln!(out, "{pad}  )");
    }
    let _ = writeln!(out, "{pad})");
}

fn write_while_stmt(
    out: &mut String,
    invariants: &[Expr],
    decreases: Option<&Expr>,
    cond: &Expr,
    body: &[Stmt],
    pad: &str,
    indent: usize,
) {
    let _ = writeln!(out, "{pad}(while");
    for inv in invariants {
        let _ = writeln!(out, "{pad}  (inv {})", format_expr(inv));
    }
    if let Some(dec) = decreases {
        let _ = writeln!(out, "{pad}  (decreases {})", format_expr(dec));
    }
    let _ = writeln!(out, "{pad}  {}", format_expr(cond));
    for s in body {
        write_stmt(out, s, indent + 2);
    }
    let _ = writeln!(out, "{pad})");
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
