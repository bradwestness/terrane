//! Quote- and escape-aware Markdown table splitter and typed value parser for `.trnspec.md`.

use crate::ast::CaseValue;
use crate::markdown::is_valid_ident;
use crate::markdown_helpers::md_err;
use crate::parser::SpecParseError;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use terrane_wasm::TypedVal;

/// Splits a Markdown table row `| a | b | c |` into trimmed cell strings while respecting
/// double-quoted strings (`"..."`, `b"..."`), escaped characters (`\"`, `\|`), backticks,
/// and nested `(...)`, `[...]`, `{...}` delimiters.
pub(crate) fn split_table_cells(line: &str, line_no: usize) -> Result<Vec<String>, SpecParseError> {
    let trimmed = line.trim();
    let inner = trimmed
        .strip_prefix('|')
        .unwrap_or(trimmed)
        .strip_suffix('|')
        .unwrap_or(trimmed.strip_prefix('|').unwrap_or(trimmed));

    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = inner.chars().peekable();
    let mut in_quote = false;
    let mut in_backtick = false;
    let mut depth = 0usize;

    while let Some(c) = chars.next() {
        if in_quote {
            cur.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else if c == '"' {
                in_quote = false;
            }
            continue;
        }
        if in_backtick {
            if c == '`' {
                in_backtick = false;
            }
            cur.push(c);
            continue;
        }
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                let _ = chars.next();
                cur.push('|');
            }
            '"' => {
                in_quote = true;
                cur.push(c);
            }
            '`' => {
                in_backtick = true;
                cur.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                cur.push(c);
            }
            '|' if depth == 0 => {
                cells.push(cur.trim().to_owned());
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    if in_quote {
        return Err(md_err(line_no, "unterminated string literal in table row"));
    }
    if in_backtick {
        return Err(md_err(line_no, "unterminated backtick span in table row"));
    }
    cells.push(cur.trim().to_owned());
    Ok(cells)
}

/// Parses a single `.trnspec.md` value cell or `### Case` field value, supporting `@file("...")`
/// relative fixture paths and spec-level `## Constants` substitution.
pub(crate) fn parse_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let s = strip_outer_backticks(raw.trim());
    if let Some(rel) = parse_file_ref(s, line_no)? {
        return Ok(CaseValue::FileBytes(rel));
    }
    parse_typed_val_with_consts(s, line_no, consts).map(CaseValue::Val)
}

/// Parses a `stdout` assertion cell: `"..."`, `@file("...")`, or a `bytes` spec constant.
pub(crate) fn parse_stdout_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let s = strip_outer_backticks(raw.trim());
    if let Some(rel) = parse_file_ref(s, line_no)? {
        return Ok(CaseValue::FileBytes(rel));
    }
    if let Some(val) = consts.get(s) {
        if let TypedVal::Bytes(b) = val {
            if std::str::from_utf8(b).is_err() {
                return Err(md_err(
                    line_no,
                    format!("constant '{s}' contains invalid UTF-8 for stdout"),
                ));
            }
            return Ok(CaseValue::Val(val.clone()));
        }
        return Err(md_err(
            line_no,
            format!("stdout constant '{s}' must be a string/bytes constant"),
        ));
    }
    let Some(rest) = s.strip_prefix('"') else {
        return Err(md_err(
            line_no,
            format!(
                "stdout cell must be a quoted string literal, constant, or @file(...), got '{raw}'"
            ),
        ));
    };
    let bytes = parse_byte_string(rest, line_no)?;
    if std::str::from_utf8(&bytes).is_err() {
        return Err(md_err(line_no, "stdout cell contains invalid UTF-8 bytes"));
    }
    Ok(CaseValue::Val(TypedVal::Bytes(bytes)))
}

fn parse_file_ref(s: &str, line_no: usize) -> Result<Option<String>, SpecParseError> {
    let Some(rest) = s.strip_prefix("@file(") else {
        return Ok(None);
    };
    let Some(inner) = rest.strip_suffix(')') else {
        return Err(md_err(line_no, "unclosed '@file(...)' fixture reference"));
    };
    let trimmed = inner.trim();
    let Some(after_q) = trimmed.strip_prefix('"') else {
        return Err(md_err(
            line_no,
            "@file(...) path must be a quoted relative string",
        ));
    };
    let bytes = parse_byte_string(after_q, line_no)?;
    let rel = String::from_utf8(bytes)
        .map_err(|_| md_err(line_no, "@file(...) path must be valid UTF-8"))?;
    let path = Path::new(&rel);
    if rel.is_empty()
        || path.is_absolute()
        || path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(md_err(
            line_no,
            format!("@file('{rel}') must be a safe relative path without '..'"),
        ));
    }
    Ok(Some(rel))
}

/// Parses a single `.trnspec.md` example cell into a [`TypedVal`], resolving `## Constants`.
pub(crate) fn parse_typed_val_with_consts(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    let s = strip_outer_backticks(raw.trim());
    if s.is_empty() {
        return Err(md_err(line_no, "empty value cell in example table"));
    }
    if let Some(rest) = s.strip_prefix("b\"") {
        return parse_byte_string(rest, line_no).map(TypedVal::Bytes);
    }
    if let Some(rest) = s.strip_prefix('"') {
        return parse_byte_string(rest, line_no).map(TypedVal::Bytes);
    }
    if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return parse_buf_literal(inner, line_no, consts).map(TypedVal::Buf);
    }
    if s == "true" {
        return Ok(TypedVal::Bool(true));
    }
    if s == "false" {
        return Ok(TypedVal::Bool(false));
    }
    if s == "unit" {
        return Ok(TypedVal::Unit);
    }
    if let Some(v) = parse_int_literal(s) {
        return Ok(TypedVal::I64(v));
    }
    if let Some(cval) = consts.get(s) {
        return Ok(cval.clone());
    }
    if s.ends_with('}')
        && let Some(brace) = s.find('{')
    {
        return parse_struct_literal(s, brace, line_no, consts);
    }
    if s.starts_with(|c: char| c.is_ascii_uppercase()) {
        return parse_enum_literal(s, line_no, consts);
    }
    Err(md_err(
        line_no,
        format!("invalid value '{raw}' in example table"),
    ))
}

/// Parses an integer literal or an `I64` spec constant.
pub(crate) fn parse_int_or_const(raw: &str, consts: &BTreeMap<String, TypedVal>) -> Option<i64> {
    let s = strip_outer_backticks(raw.trim());
    if let Some(v) = parse_int_literal(s) {
        return Some(v);
    }
    if let Some(TypedVal::I64(v)) = consts.get(s) {
        return Some(*v);
    }
    None
}

/// Parses a signed 64-bit integer in decimal or `0x`/`0X` hex (ignoring `_` and `,`).
pub(crate) fn parse_int_literal(raw: &str) -> Option<i64> {
    let s = strip_outer_backticks(raw.trim());
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if !hex.chars().any(|c| c.is_ascii_hexdigit())
            || !hex.chars().all(|c| c.is_ascii_hexdigit() || c == '_')
        {
            return None;
        }
        let clean: String = hex.chars().filter(|&c| c != '_').collect();
        let u = u64::from_str_radix(&clean, 16).ok()?;
        if neg {
            if u > (1u64 << 63) {
                return None;
            }
            Some(i64::from_le_bytes(0u64.wrapping_sub(u).to_le_bytes()))
        } else {
            Some(i64::from_le_bytes(u.to_le_bytes()))
        }
    } else {
        if !rest.starts_with(|c: char| c.is_ascii_digit())
            || !rest
                .chars()
                .all(|c| c.is_ascii_digit() || c == '_' || c == ',')
        {
            return None;
        }
        let mut clean = String::with_capacity(s.len());
        if neg {
            clean.push('-');
        }
        clean.extend(rest.chars().filter(|&c| c != '_' && c != ','));
        clean.parse::<i64>().ok()
    }
}

fn strip_outer_backticks(s: &str) -> &str {
    s.strip_prefix('`')
        .and_then(|r| r.strip_suffix('`'))
        .map_or(s, str::trim)
}

fn parse_byte_string(after_open_quote: &str, line_no: usize) -> Result<Vec<u8>, SpecParseError> {
    let Some(inner) = after_open_quote.strip_suffix('"') else {
        return Err(md_err(line_no, "unterminated string literal in table cell"));
    };
    let mut out = Vec::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push(b'\n'),
                Some('r') => out.push(b'\r'),
                Some('t') => out.push(b'\t'),
                Some('0') => out.push(0),
                Some('\\') => out.push(b'\\'),
                Some('"') => out.push(b'"'),
                Some('|') => out.push(b'|'),
                Some('x') => {
                    let h1 = chars.next().ok_or_else(|| {
                        md_err(line_no, "incomplete \\xNN hex escape in string literal")
                    })?;
                    let h2 = chars.next().ok_or_else(|| {
                        md_err(line_no, "incomplete \\xNN hex escape in string literal")
                    })?;
                    let hex = format!("{h1}{h2}");
                    let byte = u8::from_str_radix(&hex, 16)
                        .map_err(|_| md_err(line_no, format!("invalid hex escape '\\x{hex}'")))?;
                    out.push(byte);
                }
                Some(other) => {
                    return Err(md_err(
                        line_no,
                        format!("unknown string escape '\\{other}' in example cell"),
                    ));
                }
                None => {
                    return Err(md_err(line_no, "trailing backslash in string literal"));
                }
            }
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    Ok(out)
}

fn parse_buf_literal(
    inner: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<Vec<i64>, SpecParseError> {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let items = split_top_level(trimmed, ',', line_no)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let v = parse_int_or_const(&item, consts).ok_or_else(|| {
            md_err(
                line_no,
                format!("invalid integer '{item}' inside buf literal '[...]'"),
            )
        })?;
        out.push(v);
    }
    Ok(out)
}

fn parse_struct_literal(
    s: &str,
    brace_idx: usize,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    let prefix = s[..brace_idx].trim();
    let name = if prefix.is_empty() {
        None
    } else if prefix.starts_with(|c: char| c.is_ascii_uppercase()) && is_valid_ident(prefix) {
        Some(prefix.to_owned())
    } else {
        return Err(md_err(
            line_no,
            format!("invalid struct type name '{prefix}' in example cell"),
        ));
    };
    let inner = s[brace_idx + 1..s.len() - 1].trim();
    let mut fields = Vec::new();
    if !inner.is_empty() {
        for part in split_top_level(inner, ',', line_no)? {
            let Some((k, v)) = part.split_once(':') else {
                return Err(md_err(
                    line_no,
                    format!("struct field '{part}' must use 'name: value' syntax"),
                ));
            };
            let fname = k.trim();
            if !is_valid_ident(fname) {
                return Err(md_err(
                    line_no,
                    format!("invalid struct field name '{fname}'"),
                ));
            }
            fields.push((
                fname.to_owned(),
                parse_typed_val_with_consts(v.trim(), line_no, consts)?,
            ));
        }
    }
    Ok(TypedVal::Struct { name, fields })
}

fn parse_enum_literal(
    s: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    if let Some(open) = s.find('(') {
        if !s.ends_with(')') {
            return Err(md_err(line_no, format!("unclosed '(' in enum value '{s}'")));
        }
        let variant = s[..open].trim();
        if !is_valid_ident(variant) {
            return Err(md_err(
                line_no,
                format!("invalid enum variant name '{variant}'"),
            ));
        }
        let inner = s[open + 1..s.len() - 1].trim();
        let fields = if inner.is_empty() {
            Vec::new()
        } else {
            split_top_level(inner, ',', line_no)?
                .into_iter()
                .map(|part| parse_typed_val_with_consts(&part, line_no, consts))
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(TypedVal::Enum {
            variant: variant.to_owned(),
            fields,
        })
    } else if is_valid_ident(s) {
        Ok(TypedVal::Enum {
            variant: s.to_owned(),
            fields: Vec::new(),
        })
    } else {
        Err(md_err(
            line_no,
            format!("invalid enum variant literal '{s}'"),
        ))
    }
}

fn split_top_level(s: &str, delim: char, line_no: usize) -> Result<Vec<String>, SpecParseError> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars();
    let mut in_quote = false;
    let mut depth = 0usize;

    while let Some(c) = chars.next() {
        if in_quote {
            cur.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else if c == '"' {
                in_quote = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_quote = true;
                cur.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                cur.push(c);
            }
            ch if ch == delim && depth == 0 => {
                parts.push(cur.trim().to_owned());
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    if in_quote {
        return Err(md_err(line_no, "unterminated string literal in value"));
    }
    if depth != 0 {
        return Err(md_err(line_no, "unbalanced delimiters in value"));
    }
    let tail = cur.trim();
    if !tail.is_empty() {
        parts.push(tail.to_owned());
    }
    Ok(parts)
}
