//! Host runner for Terrane's 4-stage Stage-2A self-hosted WebAssembly compilation pipeline:
//! `source` → `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `wasm_emit.wasm` → validated `.wasm` bytes.

use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_parse::lex_and_parse_raw;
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

/// Runs Terrane's self-hosted IR optimizer pass (`sexpr_lexer.wasm` → `sexpr_parser.wasm` →
/// `ir_opt.wasm::optimize_ir`) on `source`, returning semantics-preserving optimized `.trn` source.
pub fn optimize_ir_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    ir_opt_wasm: &[u8],
    source: &str,
) -> Result<String, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 200_000_000,
        ..RunConfig::default()
    };
    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let opt_res = run_wasm_args(
        ir_opt_wasm,
        "optimize_ir",
        &[
            WasmArg::Bytes(source.as_bytes()),
            WasmArg::I64Buf(&raw.ast_words),
        ],
        OutputKind::Bytes,
        &run_cfg,
    )?;
    let opt_bytes = opt_res.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("ir_opt.wasm did not return optimized source bytes".to_owned())
    })?;
    if opt_bytes.is_empty() {
        return Ok(source.to_owned());
    }
    String::from_utf8(opt_bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("ir_opt.wasm returned non-UTF-8 source: {e}")))
}

/// Compiles Terrane `source` into an optimized, validated `.wasm` binary using Terrane's
/// self-hosted compiler pipeline (`sexpr_lexer` → `sexpr_parser` → `ir_opt` → `wasm_emit`).
pub fn emit_module_optimized_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    ir_opt_wasm: &[u8],
    emitter_wasm: &[u8],
    source: &str,
) -> Result<SelfHostEmitOutput, RuntimeError> {
    let opt_src = optimize_ir_with_wasm(lexer_wasm, parser_wasm, ir_opt_wasm, source)?;
    emit_module_with_wasm(lexer_wasm, parser_wasm, emitter_wasm, &opt_src)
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

    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let emit_res = run_wasm_args(
        emitter_wasm,
        "emit_module",
        &[
            WasmArg::Bytes(source.as_bytes()),
            WasmArg::I64Buf(&raw.ast_words),
        ],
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
        lex_fuel: raw.lex_fuel,
        parse_fuel: raw.parse_fuel,
        emit_fuel: emit_res.fuel_consumed,
        total_arena_bytes: raw
            .total_arena_bytes
            .saturating_add(emit_res.arena_bytes_used),
        emitter_wasm_bytes: emitter_wasm.len(),
    })
}
