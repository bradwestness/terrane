//! Host runner for Terrane's Stage-2B self-hosted SMT-LIB2 VC generator pipeline:
//! `source` → `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `smt_vcgen.wasm` → `;@@QUERY` SMT-LIB2 bundle.

use crate::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s, run_wasm_with_i64s,
};
use crate::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

/// Complete output and telemetry from running the self-hosted SMT-LIB2 VC generator pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostVcOutput {
    /// UTF-8 SMT-LIB2 query bundle delimited by `;@@QUERY ` header lines.
    pub smt_bundle: String,
    /// Number of `;@@QUERY ` obligations emitted.
    pub query_count: usize,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Fuel consumed by `smt_vcgen.wasm`.
    pub vcgen_fuel: u64,
    /// Combined arena bytes used across lex, parse, and vcgen stages.
    pub total_arena_bytes: u32,
    /// Size of the `smt_vcgen.wasm` binary itself.
    pub vcgen_wasm_bytes: usize,
}

/// Runs Terrane's self-hosted SMT-LIB2 VC generator pipeline
/// (`sexpr_lexer.wasm` → `sexpr_parser.wasm` → `smt_vcgen.wasm`) on `source`.
pub fn generate_vcs_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    vcgen_wasm: &[u8],
    source: &str,
) -> Result<SelfHostVcOutput, RuntimeError> {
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

    let vc_res = run_wasm_with_bytes_and_i64s(
        vcgen_wasm,
        "generate_vcs",
        source.as_bytes(),
        &ast_words,
        OutputKind::Bytes,
        &run_cfg,
    )?;
    let raw_bytes = vc_res.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("smt_vcgen.wasm did not return SMT-LIB2 byte buffer".to_owned())
    })?;
    let smt_bundle = String::from_utf8(raw_bytes).map_err(|e| {
        RuntimeError::Wasmtime(format!("smt_vcgen.wasm emitted non-UTF-8 SMT bundle: {e}"))
    })?;
    let query_count = smt_bundle
        .lines()
        .filter(|l| l.starts_with(";@@QUERY "))
        .count();

    Ok(SelfHostVcOutput {
        smt_bundle,
        query_count,
        lex_fuel: lex_res.fuel_consumed,
        parse_fuel: parse_res.fuel_consumed,
        vcgen_fuel: vc_res.fuel_consumed,
        total_arena_bytes: lex_res
            .arena_bytes_used
            .saturating_add(parse_res.arena_bytes_used)
            .saturating_add(vc_res.arena_bytes_used),
        vcgen_wasm_bytes: vcgen_wasm.len(),
    })
}
