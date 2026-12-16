//! Self-hosted `.trn.v.md` table-row splitter and typed value TLV decoder.
//!
//! Lexing, delimiter/escape tracking, integer/hex parsing, `@file(...)` path validation,
//! and nested `buf`/`struct`/`enum` parsing execute in `compiler/bootstrap/spec_values.wasm`;
//! this module decodes the returned TLV stream and resolves `## Constants`.

use crate::ir::{Module, Type};
use crate::spec::ast::{CaseValue, SpecParseError};
use crate::spec::markdown_helpers::{canonical_dep_type_name, md_err};
use crate::wasm::tlv::TlvReader;
use crate::wasm::{
    TypedVal, parse_int_val_self_hosted, parse_value_tlv_self_hosted, split_table_row_self_hosted,
    split_top_level_self_hosted,
};
use std::collections::BTreeMap;

const TAG_INT: u8 = 1;
const TAG_BOOL: u8 = 2;
const TAG_UNIT: u8 = 3;
const TAG_BYTES: u8 = 4;
const TAG_BUF: u8 = 5;
const TAG_STRUCT: u8 = 6;
const TAG_ENUM: u8 = 7;
const TAG_IDENT: u8 = 8;
const TAG_FILE: u8 = 9;

/// Splits a Markdown table row `| a | b | c |` into trimmed cell strings via `spec_values.wasm`.
pub(crate) fn split_table_cells(line: &str, line_no: usize) -> Result<Vec<String>, SpecParseError> {
    split_table_row_self_hosted(line)
        .map_err(|e| md_err(line_no, format!("self-hosted table splitter failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))
}

/// Splits a top-level comma-separated argument list via `spec_values.wasm`, retaining empty tail.
pub(crate) fn split_top_level_commas(
    s: &str,
    line_no: usize,
) -> Result<Vec<String>, SpecParseError> {
    split_top_level_self_hosted(s, b',', true)
        .map_err(|e| md_err(line_no, format!("self-hosted comma splitter failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))
}

fn fetch_tlv(raw: &str, line_no: usize) -> Result<Vec<u8>, SpecParseError> {
    parse_value_tlv_self_hosted(raw)
        .map_err(|e| md_err(line_no, format!("self-hosted value parser failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))
}

/// Parses a single `.trn.v.md` value cell or `### Case` field value, supporting `@file("...")`
/// relative fixture paths and spec-level `## Constants` substitution.
pub(crate) fn parse_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut r = TlvReader::new(&tlv, "value TLV");
    let map_e = |e| md_err(line_no, format!("{e}"));
    let val = if tlv.first() == Some(&TAG_FILE) {
        let _ = r.read_u8().map_err(map_e)?;
        CaseValue::FileBytes(r.read_str().map_err(map_e)?)
    } else {
        CaseValue::Val(decode_node(&mut r, line_no, consts)?)
    };
    r.expect_eof().map_err(map_e)?;
    Ok(val)
}

/// Parses a `stdout` assertion cell: `"..."`, `@file("...")`, or a `bytes` spec constant.
pub(crate) fn parse_stdout_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut r = TlvReader::new(&tlv, "value TLV");
    let map_e = |e| md_err(line_no, format!("{e}"));
    let bad = || {
        md_err(
            line_no,
            format!(
                "stdout cell must be a quoted string literal, constant, or @file(...), got '{raw}'"
            ),
        )
    };
    let res = match r.read_u8().map_err(map_e)? {
        TAG_FILE => CaseValue::FileBytes(r.read_str().map_err(map_e)?),
        TAG_IDENT => {
            let name = r.read_str().map_err(map_e)?;
            match consts.get(&name) {
                Some(TypedVal::Bytes(b)) if std::str::from_utf8(b).is_ok() => {
                    CaseValue::Val(TypedVal::Bytes(b.clone()))
                }
                Some(TypedVal::Bytes(_)) => {
                    return Err(md_err(
                        line_no,
                        format!("constant '{name}' contains invalid UTF-8 for stdout"),
                    ));
                }
                Some(_) => {
                    return Err(md_err(
                        line_no,
                        format!("stdout constant '{name}' must be a string/bytes constant"),
                    ));
                }
                None => return Err(bad()),
            }
        }
        TAG_BYTES => {
            let is_b = r.read_u8().map_err(map_e)?;
            let bytes = r.read_bytes().map_err(map_e)?;
            if is_b != 0 {
                return Err(bad());
            }
            if std::str::from_utf8(&bytes).is_err() {
                return Err(md_err(line_no, "stdout cell contains invalid UTF-8 bytes"));
            }
            CaseValue::Val(TypedVal::Bytes(bytes))
        }
        _ => return Err(bad()),
    };
    r.expect_eof().map_err(map_e)?;
    Ok(res)
}

/// Parses a single `.trn.v.md` example cell into a [`TypedVal`], resolving `## Constants`.
pub(crate) fn parse_typed_val_with_consts(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut r = TlvReader::new(&tlv, "value TLV");
    let val = decode_node(&mut r, line_no, consts)?;
    r.expect_eof()
        .map_err(|e| md_err(line_no, format!("{e}")))?;
    Ok(val)
}

/// Parses an integer literal or an `I64` spec constant.
pub(crate) fn parse_int_or_const(raw: &str, consts: &BTreeMap<String, TypedVal>) -> Option<i64> {
    if let Some(v) = parse_int_val_self_hosted(raw).ok().flatten() {
        return Some(v);
    }
    let trimmed = raw.trim();
    let s = trimmed
        .strip_prefix('`')
        .and_then(|r| r.strip_suffix('`'))
        .map_or(trimmed, str::trim);
    match consts.get(s) {
        Some(TypedVal::I64(v)) => Some(*v),
        _ => None,
    }
}

fn decode_node(
    r: &mut TlvReader<'_>,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    let map_e = |e| md_err(line_no, format!("{e}"));
    match r.read_u8().map_err(map_e)? {
        TAG_INT => Ok(TypedVal::I64(r.read_i64().map_err(map_e)?)),
        TAG_BOOL => Ok(TypedVal::Bool(r.read_u8().map_err(map_e)? != 0)),
        TAG_UNIT => Ok(TypedVal::Unit),
        TAG_BYTES => {
            let _ = r.read_u8().map_err(map_e)?;
            Ok(TypedVal::Bytes(r.read_bytes().map_err(map_e)?))
        }
        TAG_BUF => {
            let n = r.read_u32().map_err(map_e)?;
            let mut out = Vec::with_capacity(n.min(r.remaining() / 5));
            for _ in 0..n {
                match r.read_u8().map_err(map_e)? {
                    TAG_INT => out.push(r.read_i64().map_err(map_e)?),
                    TAG_IDENT => {
                        let id = r.read_str().map_err(map_e)?;
                        if let Some(TypedVal::I64(v)) = consts.get(&id) {
                            out.push(*v);
                        } else {
                            return Err(md_err(
                                line_no,
                                format!("invalid integer '{id}' inside buf literal '[...]'"),
                            ));
                        }
                    }
                    t => return Err(md_err(line_no, format!("unexpected buf TLV tag {t}"))),
                }
            }
            Ok(TypedVal::Buf(out))
        }
        TAG_STRUCT => {
            let raw_name = r.read_str().map_err(map_e)?;
            let n = r.read_u32().map_err(map_e)?;
            let mut fields = Vec::with_capacity(n.min(r.remaining() / 5));
            for _ in 0..n {
                fields.push((
                    r.read_str().map_err(map_e)?,
                    decode_node(r, line_no, consts)?,
                ));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TAG_ENUM => {
            let variant = r.read_str().map_err(map_e)?;
            let n = r.read_u32().map_err(map_e)?;
            let mut fields = Vec::with_capacity(n.min(r.remaining()));
            for _ in 0..n {
                fields.push(decode_node(r, line_no, consts)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        TAG_IDENT => {
            let id = r.read_str().map_err(map_e)?;
            if let Some(v) = consts.get(&id) {
                Ok(v.clone())
            } else if id.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                Ok(TypedVal::Enum {
                    variant: id,
                    fields: Vec::new(),
                })
            } else {
                Err(md_err(
                    line_no,
                    format!("invalid value '{id}' in example table"),
                ))
            }
        }
        TAG_FILE => Err(md_err(
            line_no,
            "@file(...) is only allowed as a top-level value cell",
        )),
        t => Err(md_err(line_no, format!("unknown value TLV tag {t}"))),
    }
}

/// Compares a runtime [`TypedVal`] against an expected spec [`TypedVal`], accounting for
/// scalar integer/bool coercion and structural enum/struct field matching against `module`.
pub(crate) fn typed_vals_match(
    actual: &TypedVal,
    expected: &TypedVal,
    ty: &Type,
    module: &Module,
) -> bool {
    if actual == expected {
        return true;
    }
    match (actual, expected) {
        (TypedVal::I32(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Bool(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Enum { variant, fields }, TypedVal::I64(tag)) if fields.is_empty() => {
            if let Type::Named(ename) = ty {
                let canon = canonical_dep_type_name(ename);
                if let Some(en) = module.enums.iter().find(|e| e.name == canon)
                    && let Some((idx, _)) = en.variant_index(variant)
                {
                    return i64::try_from(idx).ok() == Some(*tag);
                }
            }
            false
        }
        (
            TypedVal::Enum {
                variant: av,
                fields: af,
            },
            TypedVal::Enum {
                variant: ev,
                fields: ef,
            },
        ) => {
            if av != ev || af.len() != ef.len() {
                return false;
            }
            let field_tys: Vec<Type> = match ty {
                Type::Named(ename) => {
                    let canon = canonical_dep_type_name(ename);
                    module
                        .enums
                        .iter()
                        .find(|e| e.name == canon)
                        .and_then(|en| en.variant_index(av))
                        .map_or_default(|(_, v)| v.fields.clone())
                }
                _ => Vec::new(),
            };
            af.iter().zip(ef.iter()).enumerate().all(|(i, (a, e))| {
                let fty = field_tys.get(i).unwrap_or(&Type::I64);
                typed_vals_match(a, e, fty, module)
            })
        }
        (
            TypedVal::Struct {
                name: an,
                fields: af,
            },
            TypedVal::Struct {
                name: en,
                fields: ef,
            },
        ) => {
            if let (Some(a_name), Some(e_name)) = (an, en)
                && a_name != e_name
            {
                return false;
            }
            if af.len() != ef.len() {
                return false;
            }
            let expected_map: BTreeMap<&str, &TypedVal> =
                ef.iter().map(|(k, v)| (k.as_str(), v)).collect();
            let struct_def = match ty {
                Type::Named(sname) => {
                    let canon = canonical_dep_type_name(sname);
                    module.structs.iter().find(|s| s.name == canon)
                }
                _ => None,
            };
            af.iter().all(|(k, av)| {
                let Some(ev) = expected_map.get(k.as_str()) else {
                    return false;
                };
                let fty = struct_def
                    .and_then(|sd| sd.fields.iter().find(|f| f.name == *k))
                    .map_or(&Type::I64, |f| &f.ty);
                typed_vals_match(av, ev, fty, module)
            })
        }
        _ => false,
    }
}
