//! Host runner for Terrane's 3-stage Stage-1C self-hosted WebAssembly compiler pipeline:
//! `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `ir_checker.wasm`.

use crate::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s, run_wasm_with_i64s,
};
use crate::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};
use terrane_ir::Span;

/// Diagnostic code emitted by `compiler/ir_checker.trn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SelfHostDiagCode {
    /// Top-level form is not a single `(module <ns> ...)`.
    ENotModule,
    /// Invalid slash-separated module namespace.
    EInvalidNamespace,
    /// Malformed `(fn ...)` item or invalid/duplicate function name.
    EInvalidFn,
    /// Invalid ownership mode, parameter name, duplicate parameter, or unknown type.
    EInvalidParam,
    /// Unknown capability declared in `(eff ...)`.
    EUnknownEffect,
    /// Missing or unknown return type in `(ret <type>)`.
    EInvalidRet,
    /// Function is missing a `(body ...)` clause.
    EMissingBody,
    /// Body invokes an effectful operation not declared in `(eff ...)`.
    EMissingEffect,
    /// `(break)` or `(continue)` used outside a `(while ...)` or `(loop ...)`.
    EBreakOutsideLoop,
    /// Unresolved `?name` typed hole present in function body.
    EUnresolvedHole,
}

/// Structured diagnostic decoded from `ir_checker.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostDiagnostic {
    /// Machine-readable diagnostic code.
    pub code: SelfHostDiagCode,
    /// Source `line:col` span.
    pub span: Span,
    /// Human-readable message decoded from `(code, detail)`.
    pub message: String,
    /// Raw `detail` payload (e.g. missing capability bit or function index).
    pub detail: i64,
}

/// Complete result and resource profile from running the 3-stage self-hosted Wasm checker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostCheckOutput {
    /// `true` iff lexing, parsing, and IR/capability checking produced zero diagnostics.
    pub ok: bool,
    /// Number of functions checked in the module.
    pub fn_count: usize,
    /// Total diagnostics emitted by `ir_checker.wasm`.
    pub diag_count: usize,
    /// Number of `?name` typed holes detected.
    pub hole_count: usize,
    /// Union of capabilities declared across the module (`io`, `clock`, `rng`, `alloc`).
    pub effects: Vec<String>,
    /// Total `req` + `ens` + `assert` contracts found in the module.
    pub contract_count: usize,
    /// Decoded diagnostics (up to the first 64).
    pub diagnostics: Vec<SelfHostDiagnostic>,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Fuel consumed by `ir_checker.wasm`.
    pub check_fuel: u64,
    /// Combined arena bytes across all 3 stages.
    pub total_arena_bytes: u32,
    /// Size of `ir_checker.wasm` in bytes.
    pub checker_wasm_bytes: usize,
}

/// Runs the 3-stage self-hosted WebAssembly pipeline:
/// `source` → `sexpr_lexer.wasm::tokenize` → `sexpr_parser.wasm::parse_tokens` → `ir_checker.wasm::check_module`.
pub fn check_module_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    checker_wasm: &[u8],
    source: &str,
) -> Result<SelfHostCheckOutput, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 50_000_000,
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

    let check_res = run_wasm_with_bytes_and_i64s(
        checker_wasm,
        "check_module",
        source.as_bytes(),
        &ast_words,
        OutputKind::I64Buf,
        &run_cfg,
    )?;
    let words = check_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("ir_checker.wasm did not return report buffer".to_owned())
    })?;
    if words.len() < 6 {
        return Err(RuntimeError::Wasmtime(
            "ir_checker.wasm returned truncated report header".to_owned(),
        ));
    }

    let status = words[0];
    if status == 2 {
        return Err(RuntimeError::Wasmtime(
            "ir_checker.wasm rejected malformed or failed parse AST".to_owned(),
        ));
    }

    let fn_count = usize::try_from(words[1]).unwrap_or(0);
    let diag_count = usize::try_from(words[2]).unwrap_or(0);
    let hole_count = usize::try_from(words[3]).unwrap_or(0);
    let eff_mask = words[4];
    let contract_count = usize::try_from(words[5]).unwrap_or(0);

    let stored = diag_count.min(64);
    let mut diagnostics = Vec::with_capacity(stored);
    for d in 0..stored {
        let base = 6 + d * 3;
        if base + 2 >= words.len() {
            break;
        }
        let code = decode_diag_code(words[base])?;
        let span = decode_span(words[base + 1]);
        let detail = words[base + 2];
        diagnostics.push(SelfHostDiagnostic {
            code,
            span,
            message: format_diag_message(code, detail),
            detail,
        });
    }

    Ok(SelfHostCheckOutput {
        ok: status == 0 && diag_count == 0,
        fn_count,
        diag_count,
        hole_count,
        effects: decode_effect_mask(eff_mask),
        contract_count,
        diagnostics,
        lex_fuel: lex_res.fuel_consumed,
        parse_fuel: parse_res.fuel_consumed,
        check_fuel: check_res.fuel_consumed,
        total_arena_bytes: lex_res
            .arena_bytes_used
            .saturating_add(parse_res.arena_bytes_used)
            .saturating_add(check_res.arena_bytes_used),
        checker_wasm_bytes: checker_wasm.len(),
    })
}

fn decode_span(meta_word: i64) -> Span {
    let bits = u64::from_ne_bytes(meta_word.to_ne_bytes());
    let line = usize::try_from((bits >> 28) & 0x0FFF_FFFF).unwrap_or(0);
    let col = usize::try_from(bits & 0x0FFF_FFFF).unwrap_or(0);
    Span { line, col }
}

fn decode_diag_code(raw: i64) -> Result<SelfHostDiagCode, RuntimeError> {
    match raw {
        1 => Ok(SelfHostDiagCode::ENotModule),
        2 => Ok(SelfHostDiagCode::EInvalidNamespace),
        3 => Ok(SelfHostDiagCode::EInvalidFn),
        4 => Ok(SelfHostDiagCode::EInvalidParam),
        5 => Ok(SelfHostDiagCode::EUnknownEffect),
        6 => Ok(SelfHostDiagCode::EInvalidRet),
        7 => Ok(SelfHostDiagCode::EMissingBody),
        8 => Ok(SelfHostDiagCode::EMissingEffect),
        9 => Ok(SelfHostDiagCode::EBreakOutsideLoop),
        10 => Ok(SelfHostDiagCode::EUnresolvedHole),
        other => Err(RuntimeError::Wasmtime(format!(
            "unknown diagnostic code {other} from ir_checker.wasm"
        ))),
    }
}

fn decode_effect_mask(mask: i64) -> Vec<String> {
    let mut out = Vec::new();
    if (mask & 1) != 0 {
        out.push("io".to_owned());
    }
    if (mask & 2) != 0 {
        out.push("clock".to_owned());
    }
    if (mask & 4) != 0 {
        out.push("rng".to_owned());
    }
    if (mask & 8) != 0 {
        out.push("alloc".to_owned());
    }
    if (mask & 16) != 0 {
        out.push("async".to_owned());
    }
    out
}

fn format_diag_message(code: SelfHostDiagCode, detail: i64) -> String {
    match code {
        SelfHostDiagCode::ENotModule => "expected single top-level `(module <ns> ...)`".to_owned(),
        SelfHostDiagCode::EInvalidNamespace => "invalid module namespace".to_owned(),
        SelfHostDiagCode::EInvalidFn => "invalid or duplicate `(fn <name> ...)` item".to_owned(),
        SelfHostDiagCode::EInvalidParam => {
            "invalid ownership mode, duplicate parameter, or unknown parameter type".to_owned()
        }
        SelfHostDiagCode::EUnknownEffect => "unknown capability in `(eff ...)`".to_owned(),
        SelfHostDiagCode::EInvalidRet => "missing or invalid return type in `(ret ...)`".to_owned(),
        SelfHostDiagCode::EMissingBody => "function is missing required `(body ...)`".to_owned(),
        SelfHostDiagCode::EMissingEffect => {
            let eff = match detail {
                1 => "io",
                2 => "clock",
                4 => "rng",
                8 => "alloc",
                16 => "async",
                _ => "unknown",
            };
            format!("operation requires undeclared capability '{eff}'")
        }
        SelfHostDiagCode::EBreakOutsideLoop => {
            "`(break)` or `(continue)` used outside a loop".to_owned()
        }
        SelfHostDiagCode::EUnresolvedHole => "unresolved typed hole `?name` in body".to_owned(),
    }
}
