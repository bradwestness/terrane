//! Self-hosted `.trn.md` table-row splitter and typed value TLV decoder.
//!
//! Lexing, delimiter/escape tracking, integer/hex parsing, `@file(...)` path validation,
//! and nested `buf`/`struct`/`enum` parsing execute in `compiler/bootstrap/spec_values.wasm`;
//! this module decodes the returned TLV stream and resolves `## Constants`.

use crate::spec::ast::CaseValue;
use crate::spec::markdown_helpers::md_err;
use crate::spec::parser::SpecParseError;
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

/// Parses a single `.trn.md` value cell or `### Case` field value, supporting `@file("...")`
/// relative fixture paths and spec-level `## Constants` substitution.
pub(crate) fn parse_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut cur = TlvCursor {
        data: &tlv,
        pos: 0,
        line_no,
    };
    let val = if cur.data.first() == Some(&TAG_FILE) {
        let _ = cur.read_u8()?;
        CaseValue::FileBytes(cur.read_str()?)
    } else {
        CaseValue::Val(decode_node(&mut cur, consts)?)
    };
    cur.expect_eof()?;
    Ok(val)
}

/// Parses a `stdout` assertion cell: `"..."`, `@file("...")`, or a `bytes` spec constant.
pub(crate) fn parse_stdout_case_value(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<CaseValue, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut cur = TlvCursor {
        data: &tlv,
        pos: 0,
        line_no,
    };
    let bad = || {
        md_err(
            line_no,
            format!(
                "stdout cell must be a quoted string literal, constant, or @file(...), got '{raw}'"
            ),
        )
    };
    let res = match cur.read_u8()? {
        TAG_FILE => CaseValue::FileBytes(cur.read_str()?),
        TAG_IDENT => {
            let name = cur.read_str()?;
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
            let is_b = cur.read_u8()?;
            let bytes = cur.read_bytes()?;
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
    cur.expect_eof()?;
    Ok(res)
}

/// Parses a single `.trn.md` example cell into a [`TypedVal`], resolving `## Constants`.
pub(crate) fn parse_typed_val_with_consts(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    let tlv = fetch_tlv(raw, line_no)?;
    let mut cur = TlvCursor {
        data: &tlv,
        pos: 0,
        line_no,
    };
    let val = decode_node(&mut cur, consts)?;
    cur.expect_eof()?;
    Ok(val)
}

/// Parses an integer literal or an `I64` spec constant.
pub(crate) fn parse_int_or_const(raw: &str, consts: &BTreeMap<String, TypedVal>) -> Option<i64> {
    if let Some(v) = parse_int_literal(raw) {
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

/// Parses a signed 64-bit integer in decimal or `0x`/`0X` hex via `spec_values.wasm`.
pub(crate) fn parse_int_literal(raw: &str) -> Option<i64> {
    parse_int_val_self_hosted(raw).ok().flatten()
}

struct TlvCursor<'a> {
    data: &'a [u8],
    pos: usize,
    line_no: usize,
}

impl TlvCursor<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], SpecParseError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| md_err(self.line_no, "value TLV offset overflow"))?;
        let s = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| md_err(self.line_no, "truncated value TLV"))?;
        self.pos = end;
        Ok(s)
    }

    fn read_u8(&mut self) -> Result<u8, SpecParseError> {
        Ok(self.take(1)?[0])
    }

    fn read_u32(&mut self) -> Result<usize, SpecParseError> {
        let s = self.take(4)?;
        usize::try_from(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            .map_err(|_| md_err(self.line_no, "value TLV length overflow"))
    }

    fn read_i64(&mut self) -> Result<i64, SpecParseError> {
        let s = self.take(8)?;
        Ok(i64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    fn read_bytes(&mut self) -> Result<Vec<u8>, SpecParseError> {
        let len = self.read_u32()?;
        Ok(self.take(len)?.to_vec())
    }

    fn read_str(&mut self) -> Result<String, SpecParseError> {
        String::from_utf8(self.read_bytes()?)
            .map_err(|_| md_err(self.line_no, "invalid UTF-8 in value TLV"))
    }

    fn expect_eof(&self) -> Result<(), SpecParseError> {
        if self.pos != self.data.len() {
            return Err(md_err(self.line_no, "trailing bytes in value TLV"));
        }
        Ok(())
    }
}

fn decode_node(
    cur: &mut TlvCursor<'_>,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<TypedVal, SpecParseError> {
    match cur.read_u8()? {
        TAG_INT => Ok(TypedVal::I64(cur.read_i64()?)),
        TAG_BOOL => Ok(TypedVal::Bool(cur.read_u8()? != 0)),
        TAG_UNIT => Ok(TypedVal::Unit),
        TAG_BYTES => {
            let _ = cur.read_u8()?;
            Ok(TypedVal::Bytes(cur.read_bytes()?))
        }
        TAG_BUF => {
            let n = cur.read_u32()?;
            let mut out = Vec::with_capacity(n.min((cur.data.len() - cur.pos) / 5));
            for _ in 0..n {
                match cur.read_u8()? {
                    TAG_INT => out.push(cur.read_i64()?),
                    TAG_IDENT => {
                        let id = cur.read_str()?;
                        if let Some(TypedVal::I64(v)) = consts.get(&id) {
                            out.push(*v);
                        } else {
                            return Err(md_err(
                                cur.line_no,
                                format!("invalid integer '{id}' inside buf literal '[...]'"),
                            ));
                        }
                    }
                    t => return Err(md_err(cur.line_no, format!("unexpected buf TLV tag {t}"))),
                }
            }
            Ok(TypedVal::Buf(out))
        }
        TAG_STRUCT => {
            let raw_name = cur.read_str()?;
            let n = cur.read_u32()?;
            let mut fields = Vec::with_capacity(n.min((cur.data.len() - cur.pos) / 5));
            for _ in 0..n {
                fields.push((cur.read_str()?, decode_node(cur, consts)?));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TAG_ENUM => {
            let variant = cur.read_str()?;
            let n = cur.read_u32()?;
            let mut fields = Vec::with_capacity(n.min(cur.data.len() - cur.pos));
            for _ in 0..n {
                fields.push(decode_node(cur, consts)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        TAG_IDENT => {
            let id = cur.read_str()?;
            if let Some(v) = consts.get(&id) {
                Ok(v.clone())
            } else if id.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                Ok(TypedVal::Enum {
                    variant: id,
                    fields: Vec::new(),
                })
            } else {
                Err(md_err(
                    cur.line_no,
                    format!("invalid value '{id}' in example table"),
                ))
            }
        }
        TAG_FILE => Err(md_err(
            cur.line_no,
            "@file(...) is only allowed as a top-level value cell",
        )),
        t => Err(md_err(cur.line_no, format!("unknown value TLV tag {t}"))),
    }
}
