//! Host runner for Terrane's 4-stage Stage-2A self-hosted WebAssembly compilation pipeline:
//! `source` → `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `wasm_emit.wasm` → validated `.wasm` bytes.

use crate::wasm::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s, run_wasm_with_i64s,
};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

/// Complete output and telemetry from running the self-hosted WebAssembly compiler pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostEmitOutput {
    /// Emitted, `wasmparser`-validated WebAssembly 1.0 binary bytes.
    pub wasm_bytes: Vec<u8>,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Fuel consumed by `wasm_emit.wasm`.
    pub emit_fuel: u64,
    /// Combined arena bytes used across lex, parse, and emit stages.
    pub total_arena_bytes: u32,
    /// Size of the `wasm_emit.wasm` compiler binary itself.
    pub emitter_wasm_bytes: usize,
}

/// Compiles Terrane `source` into a validated `.wasm` binary using Terrane's self-hosted
/// WebAssembly compiler pipeline (`sexpr_lexer.wasm` → `sexpr_parser.wasm` → `wasm_emit.wasm`).
pub fn emit_module_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    emitter_wasm: &[u8],
    source: &str,
) -> Result<SelfHostEmitOutput, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 200_000_000,
        ..RunConfig::default()
    };

    let lex_res = run_wasm_with_bytes(
        lexer_wasm,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &run_cfg,
    )?;
    let tok_words = lex_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_lexer.wasm did not return token buffer".to_owned())
    })?;

    let parse_res = run_wasm_with_i64s(
        parser_wasm,
        "parse_tokens",
        &tok_words,
        &[],
        OutputKind::I64Buf,
        &run_cfg,
    )?;
    let ast_words = parse_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_parser.wasm did not return AST buffer".to_owned())
    })?;

    let emit_res = run_wasm_with_bytes_and_i64s(
        emitter_wasm,
        "emit_module",
        source.as_bytes(),
        &ast_words,
        OutputKind::Bytes,
        &run_cfg,
    )?;
    let wasm_bytes = emit_res.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("wasm_emit.wasm did not return .wasm byte buffer".to_owned())
    })?;
    if wasm_bytes.is_empty() {
        return Err(RuntimeError::Wasmtime(
            "wasm_emit.wasm returned empty output (invalid or unparsed module)".to_owned(),
        ));
    }

    wasmparser::Validator::new()
        .validate_all(&wasm_bytes)
        .map_err(|e| {
            RuntimeError::Wasmtime(format!(
                "self-hosted wasm_emit.wasm produced invalid WebAssembly: {e}"
            ))
        })?;

    Ok(SelfHostEmitOutput {
        wasm_bytes,
        lex_fuel: lex_res.fuel_consumed,
        parse_fuel: parse_res.fuel_consumed,
        emit_fuel: emit_res.fuel_consumed,
        total_arena_bytes: lex_res
            .arena_bytes_used
            .saturating_add(parse_res.arena_bytes_used)
            .saturating_add(emit_res.arena_bytes_used),
        emitter_wasm_bytes: emitter_wasm.len(),
    })
}
