//! Host bridge for `spec_verify.wasm` extremal boundary synthesis
//! (`synthesize_extremal_corners`).
//!
//! Spec-authoritative invariant expansion (`expand_spec_invariants`) and contract overlay
//! (`overlay_spec_contracts`) now execute directly inside `cli.wasm::run_compile_verify`.

use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_LEXER, PASS_PARSER, PASS_SPEC_VERIFY, active_seed};
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::tlv::{TlvReader, TlvWriter, pass_cfg};

/// Synthesizes valid extremal boundary tuples via `spec_verify.wasm::synthesize_extremal_corners`.
///
/// Each parameter is `(name, ty_tag)` where `ty_tag` is `1=I64, 2=I32, 3=Bool, 4=Bytes, 5=Buf, 0=Other`.
/// Returns a list of valid corner rows (each of length `params.len()`): scalars carry their `i64`
/// value (`0`/`1` for `Bool`), and `Bytes`/`Buf` carry their synthesized length.
pub fn synthesize_extremal_corners_self_hosted(
    params: &[(&str, u8)],
    req_sexpr: &str,
) -> Result<Vec<Vec<i64>>, RuntimeError> {
    let mut pw = TlvWriter::with_capacity(4 + params.len() * 16);
    pw.push_u32(params.len());
    for (name, ty_tag) in params {
        pw.push_u16_str(name);
        pw.push_u8(*ty_tag);
    }
    let params_tlv = pw.into_vec();
    let ast = lex_and_parse_raw(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        req_sexpr,
        &pass_cfg(),
    )?
    .ast_words;
    let raw = run_wasm_args(
        &active_seed(PASS_SPEC_VERIFY),
        "synthesize_extremal_corners",
        &[
            WasmArg::Bytes(&params_tlv),
            WasmArg::Bytes(req_sexpr.as_bytes()),
            WasmArg::I64Buf(&ast),
        ],
        OutputKind::Bytes,
        &pass_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime(
            "spec_verify::synthesize_extremal_corners returned no bytes".to_owned(),
        )
    })?;

    let mut r = TlvReader::new(&raw, "synthesize_extremal_corners");
    if r.read_u8()? != 0 {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::synthesize_extremal_corners invalid status".to_owned(),
        ));
    }
    let count = r.read_u32()?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = Vec::with_capacity(params.len());
        for _ in 0..params.len() {
            row.push(r.read_i64()?);
        }
        rows.push(row);
    }
    Ok(rows)
}
