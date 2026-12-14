//! Line-level directive parsers for permissions, limits, function headers, and contracts in `.trn.md`.

use crate::ast::{Budget, CapabilityPolicy, ExportSpec, ParamSpec};
use crate::expr_parser::parse_inline_expr;
use crate::markdown::is_valid_ident;
use crate::parser::SpecParseError;
use std::collections::BTreeSet;
use terrane_ir::{Effect, Type};

const ALL_EFFECTS: [Effect; 5] = [
    Effect::Io,
    Effect::Clock,
    Effect::Rng,
    Effect::Alloc,
    Effect::Async,
];

pub(crate) fn md_err(line: usize, msg: impl Into<String>) -> SpecParseError {
    SpecParseError {
        line,
        col: 1,
        message: msg.into(),
    }
}

pub(crate) fn apply_permission_bullet(
    bullet: &str,
    line_no: usize,
    policy: &mut CapabilityPolicy,
    has_only: &mut bool,
) -> Result<(), SpecParseError> {
    let Some((key, raw_vals)) = bullet.split_once(':') else {
        return Err(md_err(
            line_no,
            "permission bullet must be 'Only: ...', 'Allow: ...', or 'Deny: ...'",
        ));
    };
    let key_lc = key.trim().to_ascii_lowercase();
    let effects = parse_effect_items(raw_vals.trim(), line_no)?;
    match key_lc.as_str() {
        "only" => {
            if *has_only || policy.has_allowlist || !policy.deny.is_empty() {
                return Err(md_err(
                    line_no,
                    "'Only:' cannot be repeated or combined with 'Allow:'/'Deny:'",
                ));
            }
            *has_only = true;
            policy.has_allowlist = true;
            policy.allow.extend(effects.iter().copied());
            for eff in ALL_EFFECTS {
                if !effects.contains(&eff) {
                    policy.deny.insert(eff);
                }
            }
        }
        "allow" => {
            if *has_only {
                return Err(md_err(
                    line_no,
                    "cannot combine 'Allow:' with 'Only:' in Permissions",
                ));
            }
            policy.has_allowlist = true;
            policy.allow.extend(effects);
        }
        "deny" => {
            if *has_only {
                return Err(md_err(
                    line_no,
                    "cannot combine 'Deny:' with 'Only:' in Permissions",
                ));
            }
            policy.deny.extend(effects);
        }
        other => {
            return Err(md_err(
                line_no,
                format!("unknown permission directive '{other}'; expected Only/Allow/Deny"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn parse_effect_items(
    raw: &str,
    line_no: usize,
) -> Result<BTreeSet<Effect>, SpecParseError> {
    let cleaned = raw.trim().trim_matches('`').trim();
    if cleaned.is_empty() || cleaned.eq_ignore_ascii_case("none") || cleaned == "[]" {
        return Ok(BTreeSet::new());
    }
    let mut set = BTreeSet::new();
    for part in raw.split(',') {
        let item = part.trim().trim_matches('`').trim();
        if item.is_empty() {
            return Err(md_err(line_no, "empty entry in capability list"));
        }
        if item.eq_ignore_ascii_case("none") {
            return Err(md_err(
                line_no,
                "'none' cannot be combined with other capabilities",
            ));
        }
        let eff = match item.to_ascii_lowercase().as_str() {
            "io" => Effect::Io,
            "clock" => Effect::Clock,
            "rng" => Effect::Rng,
            "alloc" => Effect::Alloc,
            "async" => Effect::Async,
            other => {
                return Err(md_err(
                    line_no,
                    format!(
                        "unknown capability '{other}'; expected io/clock/rng/alloc/async or none"
                    ),
                ));
            }
        };
        set.insert(eff);
    }
    Ok(set)
}

pub(crate) fn apply_limit_bullet(
    bullet: &str,
    line_no: usize,
    budget: &mut Budget,
    seen: &mut BTreeSet<&'static str>,
) -> Result<(), SpecParseError> {
    let Some((raw_key, raw_val)) = bullet.split_once(':') else {
        return Err(md_err(
            line_no,
            "limit bullet must be '<Wasm size | Memory | Fuel>: <= <value>'",
        ));
    };
    let val_str = raw_val.trim().trim_start_matches("<=").trim();
    let key_lc = raw_key.trim().to_ascii_lowercase();
    match key_lc.as_str() {
        "wasm size" | "wasm" | "binary" | "binary size" | "max_wasm_bytes" => {
            if !seen.insert("max_wasm_bytes") {
                return Err(md_err(line_no, "duplicate Wasm size limit"));
            }
            let bytes = parse_byte_amount(val_str, line_no)?;
            budget.max_wasm_bytes = Some(
                usize::try_from(bytes)
                    .map_err(|_| md_err(line_no, "Wasm size limit exceeds platform usize"))?,
            );
        }
        "memory" | "arena" | "arena memory" | "max_arena_bytes" => {
            if !seen.insert("max_arena_bytes") {
                return Err(md_err(line_no, "duplicate Memory limit"));
            }
            let bytes = parse_byte_amount(val_str, line_no)?;
            budget.max_arena_bytes = Some(
                u32::try_from(bytes)
                    .map_err(|_| md_err(line_no, "Memory limit exceeds u32 bytes"))?,
            );
        }
        "fuel" | "instructions" | "max_fuel" => {
            if !seen.insert("max_fuel") {
                return Err(md_err(line_no, "duplicate Fuel limit"));
            }
            budget.max_fuel = Some(parse_u64_num(val_str, line_no)?);
        }
        other => {
            return Err(md_err(
                line_no,
                format!("unknown limit '{other}'; expected 'Wasm size', 'Memory', or 'Fuel'"),
            ));
        }
    }
    Ok(())
}

fn parse_byte_amount(raw: &str, line_no: usize) -> Result<u64, SpecParseError> {
    let cleaned = raw.trim().trim_matches('`').trim();
    let mut parts = cleaned.split_whitespace();
    let num_part = parts
        .next()
        .ok_or_else(|| md_err(line_no, "missing numeric limit value"))?;
    let unit_part = parts.next();
    if parts.next().is_some() {
        return Err(md_err(
            line_no,
            format!("unexpected tokens in byte limit '{raw}'"),
        ));
    }

    let base = parse_u64_num(num_part, line_no)?;
    let mult: u64 = match unit_part.map(str::to_ascii_lowercase).as_deref() {
        None | Some("b" | "byte" | "bytes") => 1,
        Some("kb" | "kib") => 1_024,
        Some("mb" | "mib") => 1_024 * 1_024,
        Some(other) => {
            return Err(md_err(
                line_no,
                format!("unknown byte unit '{other}'; expected B, KB, or MB"),
            ));
        }
    };
    base.checked_mul(mult)
        .ok_or_else(|| md_err(line_no, format!("byte limit overflow in '{raw}'")))
}

pub(crate) fn parse_u64_num(raw: &str, line_no: usize) -> Result<u64, SpecParseError> {
    let digits: String = raw
        .trim()
        .trim_matches('`')
        .chars()
        .filter(|&c| c != '_' && c != ',')
        .collect();
    digits
        .parse::<u64>()
        .map_err(|_| md_err(line_no, format!("invalid unsigned integer '{raw}'")))
}

pub(crate) fn parse_export_heading(
    heading: &str,
    line_no: usize,
) -> Result<ExportSpec, SpecParseError> {
    let cleaned = heading.trim().trim_matches('`').trim();
    let cleaned = cleaned.strip_prefix("fn ").unwrap_or(cleaned).trim();
    let Some(open) = cleaned.find('(') else {
        return Err(md_err(
            line_no,
            format!(
                "expected function signature heading '## `name(params) -> type`', got '{heading}'"
            ),
        ));
    };
    let Some(close) = cleaned.find(')') else {
        return Err(md_err(line_no, "unclosed '(' in function heading"));
    };
    if close < open {
        return Err(md_err(line_no, "malformed parentheses in function heading"));
    }

    let name = cleaned[..open].trim();
    if !is_valid_ident(name) {
        return Err(md_err(
            line_no,
            format!("invalid function name '{name}' in heading"),
        ));
    }

    let params_raw = cleaned[open + 1..close].trim();
    let mut params = Vec::new();
    let mut seen_params = BTreeSet::new();
    if !params_raw.is_empty() {
        for item in params_raw.split(',') {
            let Some((pname, pty)) = item.split_once(':') else {
                return Err(md_err(
                    line_no,
                    format!("parameter '{item}' must be '<name>: <type>'"),
                ));
            };
            let pname = pname.trim();
            if !is_valid_ident(pname) {
                return Err(md_err(line_no, format!("invalid parameter name '{pname}'")));
            }
            if pname == "result" {
                return Err(md_err(
                    line_no,
                    "parameter name 'result' is reserved for postconditions",
                ));
            }
            if !seen_params.insert(pname.to_owned()) {
                return Err(md_err(line_no, format!("duplicate parameter '{pname}'")));
            }
            let ty = parse_md_type(pty.trim(), line_no)?;
            params.push(ParamSpec {
                name: pname.to_owned(),
                ty,
                doc: None,
            });
        }
    }

    let tail = cleaned[close + 1..].trim();
    let ret = if tail.is_empty() {
        Type::Unit
    } else if let Some(ty_str) = tail.strip_prefix("->") {
        parse_md_type(ty_str.trim(), line_no)?
    } else {
        return Err(md_err(
            line_no,
            format!(
                "unexpected trailing text '{tail}' after function parameters; expected '-> <type>'"
            ),
        ));
    };

    Ok(ExportSpec {
        name: name.to_owned(),
        doc: None,
        params,
        ret,
        requires: Vec::new(),
        ensures: Vec::new(),
    })
}

fn parse_md_type(raw: &str, line_no: usize) -> Result<Type, SpecParseError> {
    match raw.trim() {
        "i32" => Ok(Type::I32),
        "i64" | "int" => Ok(Type::I64),
        "f64" | "float" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "unit" => Ok(Type::Unit),
        "buf" => Ok(Type::Buf),
        "bytes" => Ok(Type::Bytes),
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
