//! Host runner for Terrane's Stage-2B self-hosted SMT-LIB2 VC generator pipeline:
//! `source` → `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `smt_vcgen.wasm` → `;@@QUERY` SMT-LIB2 bundle.

use crate::wasm::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_i64s_and_args, run_wasm_with_i64s,
};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Arithmetic proof mode used by `compiler/smt_vcgen.wasm`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtMode {
    /// Unbounded mathematical `Int` arithmetic (default, fastest).
    #[default]
    Int = 0,
    /// Checked 64-bit signed arithmetic: emits Z3 overflow proof obligations on `add`/`sub`/`mul`/`neg`/`div`/`rem` and 64 MiB `alloc` bounds.
    Checked = 1,
    /// Exact 64-bit two's-complement `(_ BitVec 64)` arithmetic matching WebAssembly `i64` wrapping, truncating `bvsdiv`/`bvsrem`, masked shifts, `div_no_overflow`, and 64 MiB `alloc` bounds.
    Bv64 = 2,
}

impl SmtMode {
    /// Returns the numeric mode tag passed to `smt_vcgen.wasm::generate_vcs_mode`.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self as i64
    }

    /// Decodes a 2-bit packed mode tag (`0 = Int`, `1 = Checked`, `2 = Bv64`).
    #[must_use]
    pub const fn from_bits(bits: u64) -> Self {
        match bits & 3 {
            1 => Self::Checked,
            2 => Self::Bv64,
            _ => Self::Int,
        }
    }

    /// Returns the canonical lowercase CLI/spec name (`"int"`, `"checked"`, `"bv64"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Checked => "checked",
            Self::Bv64 => "bv64",
        }
    }
}

impl fmt::Display for SmtMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SmtMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "int" | "unbounded" => Ok(Self::Int),
            "checked" => Ok(Self::Checked),
            "bv64" | "wrapping" => Ok(Self::Bv64),
            other => Err(format!(
                "invalid SMT proof mode '{other}'; expected 'int', 'checked', or 'bv64'"
            )),
        }
    }
}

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
/// (`sexpr_lexer.wasm` → `sexpr_parser.wasm` → `smt_vcgen.wasm`) on `source` in default `Int` mode.
pub fn generate_vcs_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    vcgen_wasm: &[u8],
    source: &str,
) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_with_wasm_mode(lexer_wasm, parser_wasm, vcgen_wasm, source, SmtMode::Int)
}

/// Runs Terrane's self-hosted SMT-LIB2 VC generator pipeline on `source` under the requested [`SmtMode`].
pub fn generate_vcs_with_wasm_mode(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    vcgen_wasm: &[u8],
    source: &str,
    mode: SmtMode,
) -> Result<SelfHostVcOutput, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 400_000_000,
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

    let vc_res = run_wasm_with_bytes_i64s_and_args(
        vcgen_wasm,
        "generate_vcs_mode",
        source.as_bytes(),
        &ast_words,
        &[mode.as_i64()],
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
