//! Host bridge for `spec_verify.wasm` extremal boundary synthesis and spec-authoritative
//! contract overlay (`synthesize_extremal_corners`, `overlay_spec_contracts`).

use crate::wasm::bootstrap::{
    BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, BOOTSTRAP_SPEC_VERIFY_WASM,
};
use crate::wasm::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_i64s_and_bytes, run_wasm_with_i64s,
    run_wasm_with_raw_bufs,
};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_verify::{read_i64, read_u32};

fn verify_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    }
}

fn lex_and_parse_ast_raw(source: &str) -> Result<Vec<i64>, RuntimeError> {
    let cfg = verify_cfg();
    let lex = run_wasm_with_bytes(
        BOOTSTRAP_LEXER_WASM,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &cfg,
    )?;
    let tokens = lex.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_lexer::tokenize returned no buffer".to_owned())
    })?;
    let parsed = run_wasm_with_i64s(
        BOOTSTRAP_PARSER_WASM,
        "parse_tokens",
        &tokens,
        &[],
        OutputKind::I64Buf,
        &cfg,
    )?;
    parsed.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_parser::parse_tokens returned no buffer".to_owned())
    })
}

/// Synthesizes valid extremal boundary tuples via `spec_verify.wasm::synthesize_extremal_corners`.
///
/// Each parameter is `(name, ty_tag)` where `ty_tag` is `1=I64, 2=I32, 3=Bool, 4=Bytes, 5=Buf, 0=Other`.
/// Returns a list of valid corner rows (each of length `params.len()`): scalars carry their `i64`
/// value (`0`/`1` for `Bool`), and `Bytes`/`Buf` carry their synthesized length.
pub fn synthesize_extremal_corners_self_hosted(
    params: &[(&str, u8)],
    req_sexpr: &str,
) -> Result<Vec<Vec<i64>>, RuntimeError> {
    let mut params_tlv = Vec::with_capacity(4 + params.len() * 16);
    let pcnt = u32::try_from(params.len())
        .map_err(|_| RuntimeError::Wasmtime("too many params".to_owned()))?;
    params_tlv.extend_from_slice(&pcnt.to_le_bytes());
    for (name, ty_tag) in params {
        let nlen = u16::try_from(name.len())
            .map_err(|_| RuntimeError::Wasmtime("param name > u16".to_owned()))?;
        params_tlv.extend_from_slice(&nlen.to_le_bytes());
        params_tlv.extend_from_slice(name.as_bytes());
        params_tlv.push(*ty_tag);
    }
    let ast = lex_and_parse_ast_raw(req_sexpr)?;
    let mut ast_bytes = Vec::with_capacity(ast.len() * 8);
    for w in &ast {
        ast_bytes.extend_from_slice(&w.to_le_bytes());
    }
    let p_len = u32::try_from(params_tlv.len())
        .map_err(|_| RuntimeError::Wasmtime("params_tlv > u32".to_owned()))?;
    let r_len = u32::try_from(req_sexpr.len())
        .map_err(|_| RuntimeError::Wasmtime("req_sexpr > u32".to_owned()))?;
    let a_len =
        u32::try_from(ast.len()).map_err(|_| RuntimeError::Wasmtime("req_ast > u32".to_owned()))?;
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_SPEC_VERIFY_WASM,
        "synthesize_extremal_corners",
        &[],
        &[
            (&params_tlv, p_len),
            (req_sexpr.as_bytes(), r_len),
            (&ast_bytes, a_len),
        ],
        &[],
        OutputKind::Bytes,
        &verify_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime(
            "spec_verify::synthesize_extremal_corners returned no bytes".to_owned(),
        )
    })?;

    if raw.len() < 5 || raw[0] != 0 {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::synthesize_extremal_corners invalid output".to_owned(),
        ));
    }
    let mut pos = 1usize;
    let count = read_u32(&raw, &mut pos, "synthesize_extremal_corners")?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = Vec::with_capacity(params.len());
        for _ in 0..params.len() {
            row.push(read_i64(&raw, &mut pos, "synthesize_extremal_corners")?);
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
    let ast = lex_and_parse_ast_raw(mod_src)?;
    let raw = run_wasm_with_bytes_i64s_and_bytes(
        BOOTSTRAP_SPEC_VERIFY_WASM,
        "overlay_spec_contracts",
        mod_src.as_bytes(),
        &ast,
        exports_tlv,
        OutputKind::Bytes,
        &verify_cfg(),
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
        if let Some(msgs) = decode_error_list(rest) {
            return Ok(Err(msgs));
        }
        return Ok(Err(vec![String::from_utf8_lossy(rest).into_owned()]));
    }
    Err(RuntimeError::Wasmtime(format!(
        "spec_verify::overlay_spec_contracts bad status {tag}"
    )))
}

fn decode_error_list(rest: &[u8]) -> Option<Vec<String>> {
    if rest.len() < 4 {
        return None;
    }
    let mut pos = 0usize;
    let cnt = read_u32(rest, &mut pos, "overlay_spec_contracts").ok()?;
    let mut msgs = Vec::with_capacity(cnt.min(64));
    for _ in 0..cnt {
        let mlen = read_u32(rest, &mut pos, "overlay_spec_contracts").ok()?;
        let mend = pos.checked_add(mlen)?;
        let msg = std::str::from_utf8(rest.get(pos..mend)?).ok()?;
        msgs.push(msg.to_owned());
        pos = mend;
    }
    (pos == rest.len() && !msgs.is_empty()).then_some(msgs)
}
