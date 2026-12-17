//! Self-hosted VerifiedMark (`.trn.v.md`) specification parser bridge.
//!
//! All structural Markdown scanning, constant/value resolution, inline infix
//! lowering, scenario/case/FSM/sequence/property/simulate hydration, and
//! constant substitution run in-process inside Terrane's self-hosted
//! `cli.wasm::parse_spec_full` (`plates/cli/spec/`). This module decodes the
//! returned binary TLV frame into the canonical [`Spec`] AST.

use crate::ir::{SExpr, Type};
use crate::spec::ast::{
    Budget, CapabilityPolicy, CaseValue, DepSpec, ExpectFailure, ExportSpec, ParamSpec, RouteSpec,
    Spec, SpecParseError, TypeInvariant,
};
use crate::spec::markdown_values::decode_scenarios;
use crate::spec::policy::mask_to_effects;
use crate::wasm::tlv::{TlvReader, call_wasm_bytes};
use crate::wasm::{BOOTSTRAP_CLI_WASM, SmtMode, TypedVal, parse_sexprs};
use std::borrow::Cow;
use std::collections::BTreeMap;

const TAG_INT: u8 = 1;
const TAG_BOOL: u8 = 2;
const TAG_UNIT: u8 = 3;
const TAG_BYTES: u8 = 4;
const TAG_BUF: u8 = 5;
const TAG_STRUCT: u8 = 6;
const TAG_ENUM: u8 = 7;
const TAG_FILE: u8 = 9;

pub(crate) fn md_err(line: usize, msg: impl Into<String>) -> SpecParseError {
    SpecParseError {
        line: line.max(1),
        col: 1,
        message: msg.into(),
    }
}

/// Parses a VerifiedMark (`.trn.v.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let raw = call_wasm_bytes(
        BOOTSTRAP_CLI_WASM,
        "parse_spec_full",
        &[],
        &[input.as_bytes()],
        &[],
    )
    .map_err(|e| {
        md_err(
            1,
            format!("self-hosted cli.wasm::parse_spec_full failed: {e}"),
        )
    })?;

    let mut r = TlvReader::new(&raw, "parse_spec_full");
    let status = r.read_u8().map_err(rt_err)?;
    if status != 0 {
        let line = r.read_u32().map_err(rt_err)?;
        let msg = String::from_utf8(r.rest().to_vec())
            .map_err(|e| md_err(line, format!("invalid UTF-8 error message: {e}")))?;
        return Err(md_err(line, msg));
    }
    decode_spec_tlv(&mut r)
}

pub(crate) fn rt_err(e: impl std::fmt::Display) -> SpecParseError {
    md_err(1, format!("parse_spec_full TLV decode failed: {e}"))
}

pub(crate) fn read_opt_str(r: &mut TlvReader<'_>) -> Result<Option<String>, SpecParseError> {
    if r.read_u8().map_err(rt_err)? != 0 {
        Ok(Some(r.read_str().map_err(rt_err)?))
    } else {
        Ok(None)
    }
}

fn parse_type_name(s: String) -> Type {
    match s.as_str() {
        "i64" => Type::I64,
        "i32" => Type::I32,
        "f64" => Type::F64,
        "bool" => Type::Bool,
        "unit" => Type::Unit,
        "buf" => Type::Buf,
        "bytes" => Type::Bytes,
        _ => Type::Named(s),
    }
}

pub(crate) fn parse_single_sexpr(src: &str) -> Result<SExpr, SpecParseError> {
    let mut parsed = parse_sexprs(src)
        .map_err(|e| md_err(1, format!("self-hosted S-expr parse failed: {e}")))?
        .map_err(|e| md_err(1, e.to_string()))?;
    if parsed.exprs.len() != 1 {
        return Err(md_err(
            1,
            format!(
                "expected single lowered expression, got {}",
                parsed.exprs.len()
            ),
        ));
    }
    Ok(parsed.exprs.remove(0))
}

fn decode_spec_val(r: &mut TlvReader<'_>) -> Result<TypedVal, SpecParseError> {
    match r.read_u8().map_err(rt_err)? {
        TAG_INT => Ok(TypedVal::I64(r.read_i64().map_err(rt_err)?)),
        TAG_BOOL => Ok(TypedVal::Bool(r.read_u8().map_err(rt_err)? != 0)),
        TAG_UNIT => Ok(TypedVal::Unit),
        TAG_BYTES => {
            let _is_b_lit = r.read_u8().map_err(rt_err)?;
            Ok(TypedVal::Bytes(r.read_bytes().map_err(rt_err)?))
        }
        TAG_BUF => {
            let cnt = r.read_u32().map_err(rt_err)?;
            let mut elems = Vec::with_capacity(cnt.min(r.remaining() / 9));
            for _ in 0..cnt {
                let etag = r.read_u8().map_err(rt_err)?;
                if etag != TAG_INT {
                    return Err(md_err(1, format!("unexpected buf element tag {etag}")));
                }
                elems.push(r.read_i64().map_err(rt_err)?);
            }
            Ok(TypedVal::Buf(elems))
        }
        TAG_STRUCT => {
            let raw_name = r.read_str().map_err(rt_err)?;
            let cnt = r.read_u32().map_err(rt_err)?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                let k = r.read_str().map_err(rt_err)?;
                let v = decode_spec_val(r)?;
                fields.push((k, v));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TAG_ENUM => {
            let variant = r.read_str().map_err(rt_err)?;
            let cnt = r.read_u32().map_err(rt_err)?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push(decode_spec_val(r)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        tag => Err(md_err(1, format!("unknown spec value tag {tag}"))),
    }
}

pub(crate) fn decode_case_val(r: &mut TlvReader<'_>) -> Result<CaseValue, SpecParseError> {
    let peek = *r
        .rest()
        .first()
        .ok_or_else(|| md_err(1, "truncated CaseValue TLV"))?;
    if peek == TAG_FILE {
        let _ = r.read_u8().map_err(rt_err)?;
        return Ok(CaseValue::FileBytes(r.read_str().map_err(rt_err)?));
    }
    Ok(CaseValue::Val(decode_spec_val(r)?))
}

pub(crate) fn decode_case_val_list(
    r: &mut TlvReader<'_>,
) -> Result<Vec<CaseValue>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut out = Vec::with_capacity(cnt.min(64));
    for _ in 0..cnt {
        out.push(decode_case_val(r)?);
    }
    Ok(out)
}

fn decode_spec_tlv(r: &mut TlvReader<'_>) -> Result<Spec, SpecParseError> {
    let name = r.read_str().map_err(rt_err)?;
    let doc = read_opt_str(r)?;
    let has_allowlist = r.read_u8().map_err(rt_err)? != 0;
    let allow_mask = u16::try_from(r.read_u16().map_err(rt_err)?).unwrap_or(0);
    let deny_mask = u16::try_from(r.read_u16().map_err(rt_err)?).unwrap_or(0);
    let max_wasm = r.read_i64().map_err(rt_err)?;
    let max_arena = r.read_i64().map_err(rt_err)?;
    let max_fuel = r.read_i64().map_err(rt_err)?;
    let smt_explicit = r.read_u8().map_err(rt_err)? != 0;
    let smt_bits = r.read_u8().map_err(rt_err)?;
    let is_test_spec = r.read_u8().map_err(rt_err)? != 0;
    let is_interface = r.read_u8().map_err(rt_err)? != 0;
    let expect_failure = if r.read_u8().map_err(rt_err)? != 0 {
        let stage = r.read_str().map_err(rt_err)?;
        let contains = read_opt_str(r)?;
        Some(ExpectFailure { stage, contains })
    } else {
        None
    };

    let deps = decode_deps(r)?;
    let constants = decode_constants(r)?;
    let invariants = decode_invariants(r)?;
    let exports = decode_exports(r)?;
    let bindings = decode_bindings(r)?;
    let routes = decode_routes(r)?;
    let scenarios = decode_scenarios(r)?;
    let opt_u32 = |v: i64| (v >= 0).then(|| u32::try_from(v).unwrap_or(u32::MAX));
    let read_opt = |r: &mut TlvReader<'_>| r.read_i64().map(opt_u32).map_err(rt_err);
    let [
        max_fn_params,
        max_fn_branches,
        max_loop_depth,
        max_fn_lines,
        max_file_lines,
    ] = if r.rest().is_empty() {
        [None; 5]
    } else {
        [
            read_opt(r)?,
            read_opt(r)?,
            read_opt(r)?,
            read_opt(r)?,
            read_opt(r)?,
        ]
    };
    let vflags = r.rest().first().copied().unwrap_or(0);
    if !r.rest().is_empty() {
        let _ = r.read_u8().map_err(rt_err)?;
    }
    r.expect_eof().map_err(rt_err)?;

    Ok(Spec {
        name,
        version: "v1".to_owned(),
        doc,
        capabilities: CapabilityPolicy {
            has_allowlist,
            allow: mask_to_effects(allow_mask),
            deny: mask_to_effects(deny_mask),
        },
        deps,
        constants,
        invariants,
        exports,
        budget: Budget {
            max_wasm_bytes: (max_wasm >= 0).then(|| usize::try_from(max_wasm).unwrap_or(0)),
            max_arena_bytes: (max_arena >= 0).then(|| u32::try_from(max_arena).unwrap_or(0)),
            max_fuel: (max_fuel >= 0).then(|| u64::try_from(max_fuel).unwrap_or(0)),
            smt_mode: smt_explicit.then(|| SmtMode::from_bits(u64::from(smt_bits))),
            max_fn_params,
            max_fn_branches,
            max_loop_depth,
            max_fn_lines,
            max_file_lines,
        },
        scenarios,
        is_test_spec,
        is_interface,
        bindings,
        expect_failure,
        routes,
        v02_flags: vflags,
    })
}

fn decode_deps(r: &mut TlvReader<'_>) -> Result<Vec<DepSpec>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut deps = Vec::with_capacity(cnt.min(64));
    for _ in 0..cnt {
        let plate = r.read_str().map_err(rt_err)?;
        let hash = read_opt_str(r)?;
        let raw_mask = r.read_u32().map_err(rt_err)?;
        let allow = (raw_mask != u32::MAX as usize)
            .then(|| mask_to_effects(u16::try_from(raw_mask).unwrap_or(0)));
        deps.push(DepSpec { plate, hash, allow });
    }
    Ok(deps)
}

fn decode_constants(r: &mut TlvReader<'_>) -> Result<BTreeMap<String, TypedVal>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut constants = BTreeMap::new();
    for _ in 0..cnt {
        let k = r.read_str().map_err(rt_err)?;
        let v = decode_spec_val(r)?;
        constants.insert(k, v);
    }
    Ok(constants)
}

fn decode_invariants(r: &mut TlvReader<'_>) -> Result<Vec<TypeInvariant>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut invariants = Vec::with_capacity(cnt.min(64));
    for _ in 0..cnt {
        let type_name = r.read_str().map_err(rt_err)?;
        let expr_src = r.read_str().map_err(rt_err)?;
        invariants.push(TypeInvariant {
            type_name,
            expr: parse_single_sexpr(&expr_src)?,
        });
    }
    Ok(invariants)
}

fn decode_exports(r: &mut TlvReader<'_>) -> Result<Vec<ExportSpec>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut exports = Vec::with_capacity(cnt.min(128));
    for _ in 0..cnt {
        let name = r.read_str().map_err(rt_err)?;
        let doc = read_opt_str(r)?;
        let pcnt = r.read_u32().map_err(rt_err)?;
        let mut params = Vec::with_capacity(pcnt.min(32));
        for _ in 0..pcnt {
            let pname = r.read_str().map_err(rt_err)?;
            let pty = parse_type_name(r.read_str().map_err(rt_err)?);
            let pdoc = read_opt_str(r)?;
            params.push(ParamSpec {
                name: pname,
                ty: pty,
                doc: pdoc,
            });
        }
        let ret = parse_type_name(r.read_str().map_err(rt_err)?);
        let rcnt = r.read_u32().map_err(rt_err)?;
        let mut requires = Vec::with_capacity(rcnt.min(64));
        for _ in 0..rcnt {
            requires.push(parse_single_sexpr(&r.read_str().map_err(rt_err)?)?);
        }
        let ecnt = r.read_u32().map_err(rt_err)?;
        let mut ensures = Vec::with_capacity(ecnt.min(64));
        for _ in 0..ecnt {
            ensures.push(parse_single_sexpr(&r.read_str().map_err(rt_err)?)?);
        }
        exports.push(ExportSpec {
            name,
            doc,
            params,
            ret,
            requires,
            ensures,
        });
    }
    Ok(exports)
}

fn decode_bindings(r: &mut TlvReader<'_>) -> Result<BTreeMap<String, String>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut bindings = BTreeMap::new();
    for _ in 0..cnt {
        let iface = r.read_str().map_err(rt_err)?;
        let target = r.read_str().map_err(rt_err)?;
        bindings.insert(iface, target);
    }
    Ok(bindings)
}

fn decode_routes(r: &mut TlvReader<'_>) -> Result<Vec<RouteSpec>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut routes = Vec::with_capacity(cnt.min(128));
    for _ in 0..cnt {
        let method = r.read_str().map_err(rt_err)?;
        let path = r.read_str().map_err(rt_err)?;
        let handler = r.read_str().map_err(rt_err)?;
        routes.push(RouteSpec {
            method,
            path,
            handler,
        });
    }
    Ok(routes)
}

pub(crate) fn is_valid_namespace(s: &str) -> bool {
    !s.is_empty()
        && s.split('/')
            .all(|p| !p.starts_with('-') && is_valid_ident(&p.replace('-', "_")))
}

pub(crate) fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn canonical_dep_type_name(raw: &str) -> Cow<'_, str> {
    let Some((ns, ty)) = raw.split_once("::") else {
        return Cow::Borrowed(raw);
    };
    if ns.is_empty()
        || !ns.split('/').all(is_valid_ident)
        || !is_valid_ident(ty)
        || !ty.as_bytes()[0].is_ascii_uppercase()
    {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(6 + ns.len() + ty.len());
    out.push_str("Dep_");
    for b in ns.bytes() {
        out.push(if b.is_ascii_alphanumeric() {
            char::from(b)
        } else {
            '_'
        });
    }
    out.push_str("__");
    out.push_str(ty);
    Cow::Owned(out)
}
