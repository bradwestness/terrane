//! Contract-bullet and type-token helpers for Executable Markdown (`.trn.md`) specs.
//!
//! Structural headings, permissions, limits, dependencies, and export signatures are parsed
//! directly by Terrane's self-hosted `compiler/bootstrap/spec_parser.wasm`.

use crate::ast::ExportSpec;
use crate::expr_parser::parse_inline_expr;
use crate::markdown::is_valid_ident;
use crate::parser::SpecParseError;
use terrane_ir::Type;

pub(crate) fn md_err(line: usize, msg: impl Into<String>) -> SpecParseError {
    SpecParseError {
        line,
        col: 1,
        message: msg.into(),
    }
}

pub(crate) fn parse_u64_num(raw: &str, line_no: usize) -> Result<u64, SpecParseError> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|&c| c != '_' && c != ',')
        .collect();
    clean
        .parse::<u64>()
        .map_err(|_| md_err(line_no, format!("expected unsigned integer, got '{raw}'")))
}

pub(crate) fn parse_md_type(raw: &str, line_no: usize) -> Result<Type, SpecParseError> {
    match raw.trim() {
        "i32" => Ok(Type::I32),
        "i64" | "int" => Ok(Type::I64),
        "f64" | "float" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "unit" | "void" => Ok(Type::Unit),
        "buf" | "buffer" => Ok(Type::Buf),
        "bytes" | "string" | "str" => Ok(Type::Bytes),
        other if is_valid_ident(other) && other.as_bytes()[0].is_ascii_uppercase() => {
            Ok(Type::Named(other.to_owned()))
        }
        other => Err(md_err(
            line_no,
            format!(
                "unknown type '{other}'; expected int/i64/i32/f64/bool/unit/buf/bytes or Struct/Enum"
            ),
        )),
    }
}

pub(crate) fn parse_contract_bullet(
    bullet: &str,
    line_no: usize,
    exp: &mut ExportSpec,
) -> Result<(), SpecParseError> {
    if let Some(rest) = strip_directive_prefix(bullet, &["given", "requires"]) {
        let expr_str = extract_code_or_rest(rest);
        if expr_str.is_empty() {
            return Err(md_err(
                line_no,
                "empty precondition in 'Given'/'Requires' bullet",
            ));
        }
        exp.requires.push(parse_inline_expr(expr_str, line_no)?);
        return Ok(());
    }
    if let Some(rest) = strip_directive_prefix(bullet, &["always returns", "returns", "ensures"]) {
        let raw_expr = extract_code_or_rest(rest);
        if raw_expr.is_empty() {
            return Err(md_err(
                line_no,
                "empty postcondition in 'Returns'/'Ensures' bullet",
            ));
        }
        let expr_owned = if starts_with_cmp_op(raw_expr) {
            format!("result {raw_expr}")
        } else {
            raw_expr.to_owned()
        };
        exp.ensures.push(parse_inline_expr(&expr_owned, line_no)?);
        return Ok(());
    }
    if let Some(rest) = strip_directive_prefix(bullet, &["param", "parameter"]) {
        let Some((raw_name, raw_desc)) = rest.split_once(':') else {
            return Err(md_err(
                line_no,
                "parameter doc bullet must be 'Param `name`: <description>'",
            ));
        };
        let pname = raw_name.trim().trim_matches('`').trim();
        let desc = raw_desc.trim();
        if desc.is_empty() {
            return Err(md_err(
                line_no,
                format!("empty description for parameter '{pname}'"),
            ));
        }
        let Some(param) = exp.params.iter_mut().find(|p| p.name == pname) else {
            return Err(md_err(
                line_no,
                format!(
                    "unknown parameter '{pname}' in Param bullet for '{}'",
                    exp.name
                ),
            ));
        };
        param.doc = Some(desc.to_owned());
        return Ok(());
    }
    Err(md_err(
        line_no,
        format!(
            "unrecognized contract bullet '{bullet}'; expected 'Given ...', 'Requires ...', 'Returns ...', 'Always returns ...', 'Ensures ...', or 'Param `name`: ...'"
        ),
    ))
}

fn strip_directive_prefix<'a>(bullet: &'a str, keywords: &[&str]) -> Option<&'a str> {
    let lower = bullet.to_ascii_lowercase();
    for kw in keywords {
        if let Some(after) = lower.strip_prefix(kw) {
            let first = after.chars().next();
            if matches!(first, Some(' ' | '\t' | ':')) {
                let rest = bullet[kw.len()..].trim_start();
                let rest = rest.strip_prefix(':').unwrap_or(rest).trim();
                return Some(rest);
            }
        }
    }
    None
}

fn starts_with_cmp_op(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with(">=")
        || t.starts_with("<=")
        || t.starts_with("==")
        || t.starts_with("!=")
        || t.starts_with('>')
        || t.starts_with('<')
}

pub(crate) fn extract_code_or_rest(s: &str) -> &str {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix('`').and_then(|v| v.strip_suffix('`')) {
        inner.trim()
    } else {
        t
    }
}
