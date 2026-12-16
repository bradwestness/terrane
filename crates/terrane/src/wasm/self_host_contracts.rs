//! Host bridge for `spec_verify.wasm` extremal boundary synthesis and spec-authoritative
//! contract overlay (`synthesize_extremal_corners`, `overlay_spec_contracts`).

use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes_i64s_and_bytes, run_wasm_with_raw_bufs};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_LEXER, PASS_PARSER, PASS_SPEC_VERIFY, active_seed};
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::tlv::{TlvReader, TlvWriter, pass_cfg, u32_len};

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
    let mut aw = TlvWriter::with_capacity(ast.len() * 8);
    for &w in &ast {
        aw.push_i64(w);
    }
    let ast_bytes = aw.into_vec();
    let raw = run_wasm_with_raw_bufs(
        &active_seed(PASS_SPEC_VERIFY),
        "synthesize_extremal_corners",
        &[],
        &[
            (&params_tlv, u32_len(params_tlv.len(), "params_tlv")?),
            (req_sexpr.as_bytes(), u32_len(req_sexpr.len(), "req_sexpr")?),
            (&ast_bytes, u32_len(ast.len(), "req_ast")?),
        ],
        &[],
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

/// Validates export signatures and overlays spec-authoritative `(req)`/`(ens)` clauses directly
/// onto `mod_src` via `spec_verify.wasm::overlay_spec_contracts`.
///
/// Returns `Ok(Ok(contracted_src))` on success, or `Ok(Err(export_error_messages))` when one or
/// more export signature/duplicate/missing-function errors are detected.
pub fn overlay_spec_contracts_self_hosted(
    mod_src: &str,
    exports_tlv: &[u8],
) -> Result<Result<String, Vec<String>>, RuntimeError> {
    let ast = lex_and_parse_raw(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        mod_src,
        &pass_cfg(),
    )?
    .ast_words;
    let raw = run_wasm_with_bytes_i64s_and_bytes(
        &active_seed(PASS_SPEC_VERIFY),
        "overlay_spec_contracts",
        mod_src.as_bytes(),
        &ast,
        exports_tlv,
        OutputKind::Bytes,
        &pass_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_verify::overlay_spec_contracts returned no bytes".to_owned())
    })?;

    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::overlay_spec_contracts empty output".to_owned(),
        ));
    };
    if tag == 0 {
        let src = String::from_utf8(rest.to_vec()).map_err(|e| {
            RuntimeError::Wasmtime(format!(
                "spec_verify::overlay_spec_contracts bad UTF-8: {e}"
            ))
        })?;
        return Ok(Ok(src));
    }
    if tag == 1 {
        let mut r = TlvReader::new(rest, "overlay_spec_contracts");
        if let Ok(msgs) = r.read_str_list()
            && r.expect_eof().is_ok()
            && !msgs.is_empty()
        {
            return Ok(Err(msgs));
        }
        return Ok(Err(vec![String::from_utf8_lossy(rest).into_owned()]));
    }
    Err(RuntimeError::Wasmtime(format!(
        "spec_verify::overlay_spec_contracts bad status {tag}"
    )))
}

/// Validates and expands module-level `## Invariants` onto `exports_tlv` via
/// `spec_verify.wasm::expand_spec_invariants`.
///
/// Returns `Ok(Ok(expanded_exports_tlv))` on success, or `Ok(Err(messages))` when any
/// invariant references an unknown struct.
pub fn expand_spec_invariants_self_hosted(
    mod_src: &str,
    invs_tlv: &[u8],
    exports_tlv: &[u8],
) -> Result<Result<Vec<u8>, Vec<String>>, RuntimeError> {
    let ast = lex_and_parse_raw(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        mod_src,
        &pass_cfg(),
    )?
    .ast_words;
    let mut aw = TlvWriter::with_capacity(ast.len() * 8);
    for &w in &ast {
        aw.push_i64(w);
    }
    let ast_bytes = aw.into_vec();
    let raw = run_wasm_with_raw_bufs(
        &active_seed(PASS_SPEC_VERIFY),
        "expand_spec_invariants",
        &[],
        &[
            (mod_src.as_bytes(), u32_len(mod_src.len(), "mod_src")?),
            (&ast_bytes, u32_len(ast.len(), "mod_ast")?),
            (invs_tlv, u32_len(invs_tlv.len(), "invs_tlv")?),
            (exports_tlv, u32_len(exports_tlv.len(), "exports_tlv")?),
        ],
        &[],
        OutputKind::Bytes,
        &pass_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_verify::expand_spec_invariants returned no bytes".to_owned())
    })?;

    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::expand_spec_invariants empty output".to_owned(),
        ));
    };
    if tag == 0 {
        return Ok(Ok(rest.to_vec()));
    }
    if tag == 1 {
        let mut r = TlvReader::new(rest, "expand_spec_invariants");
        if let Ok(msgs) = r.read_str_list()
            && r.expect_eof().is_ok()
            && !msgs.is_empty()
        {
            return Ok(Err(msgs));
        }
        return Ok(Err(vec![String::from_utf8_lossy(rest).into_owned()]));
    }
    Err(RuntimeError::Wasmtime(format!(
        "spec_verify::expand_spec_invariants bad status {tag}"
    )))
}
