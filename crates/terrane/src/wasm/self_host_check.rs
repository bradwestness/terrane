//! Host runner for Terrane's 3-stage self-hosted WebAssembly compiler pipeline:
//! `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `ir_checker.wasm`.

use crate::ir::Span;
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args};
use crate::wasm::runtime::RuntimeError;
pub use crate::wasm::self_host_check_fmt::format_source_snippet;
use crate::wasm::self_host_check_fmt::{
    code_str_for, decode_diag_code, decode_effect_mask, decode_span, format_diag_message,
};
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::tlv::pass_cfg;
use serde::{Deserialize, Serialize};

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
    /// Undefined variable or constant (`E0101`).
    EUndefinedVar,
    /// Type mismatch (`E0102`).
    ETypeMismatch,
    /// Invalid operator operand types (`E0103`).
    EInvalidOp,
    /// Call to undefined function (`E0104`).
    EUndefinedFn,
    /// Wrong argument, field, or pattern binding count (`E0105`).
    EWrongArity,
    /// Unknown named struct or enum type (`E0106`).
    EUnknownType,
    /// Unknown struct field name (`E0107`).
    EUnknownField,
    /// Unknown enum variant name (`E0108`).
    EUnknownVariant,
    /// Function body does not return on all control-flow paths (`E0109`).
    EMissingReturn,
    /// Non-exhaustive `(match ...)` missing at least one enum variant (`E0111`).
    ENonExhaustiveMatch,
    /// Duplicate variant arm in `(match ...)` (`E0112`).
    EDuplicateMatchArm,
    /// Unreachable arm after wildcard `_` in `(match ...)` (`E0113`).
    EUnreachableMatchArm,
    /// Redundant wildcard `_` arm when all variants are already covered (`E0114`).
    ERedundantWildcard,
    /// Duplicate or colliding module-level `(const ...)` (`E0120`).
    EDuplicateConst,
    /// Use of a linear resource after move (`E0201`).
    EUseAfterMove,
    /// Illegal `mut` or `mv` pass of a `ref` borrow or `const bytes` (`E0202`).
    ERefBorrowViolation,
    /// Assignment `(set ...)` to an immutable binding or `const` (`E0203`).
    ESetImmutable,
    /// Exclusive aliasing in the same call or concurrent `join`/`race` data race (`E0204`).
    EAliasingConflict,
    /// Effectful operation invoked inside a pure `req`/`ens`/`inv` contract (`E0302`).
    EEffectInContract,
    /// Duplicate binding, struct/enum, field, or variant declaration (`E0002`).
    EDuplicateDecl,
    /// Value, outer-struct mutation, or control-flow escapes an `(arena_scope ...)` block (`E0205`).
    EArenaEscape,
    /// Compiler fixed table capacity exceeded (`E0003`).
    ECapacityExceeded,
    /// Function parameter count exceeds structural complexity ceiling (`E0401`).
    EMaxFnParams,
    /// Function decision branch count exceeds structural complexity ceiling (`E0402`).
    EMaxFnBranches,
    /// Function loop nesting depth exceeds structural complexity ceiling (`E0403`).
    EMaxLoopDepth,
    /// Function source line count exceeds structural complexity ceiling (`E0404`).
    EMaxFnLines,
    /// Source file line count exceeds structural complexity ceiling (`E0405`).
    EMaxFileLines,
}

impl SelfHostDiagCode {
    /// Returns the stable Terrane error code string (e.g. `"E0102"`, `"E0204"`, `"E0301"`, `"HOLE"`).
    #[must_use]
    pub const fn code_str(self) -> &'static str {
        code_str_for(self)
    }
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
    /// Raw `detail` payload (e.g. missing capability bit or source span).
    pub detail: i64,
    /// Optional single-line source excerpt with caret pointing at `span`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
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
    /// Union of capabilities declared across the module (`io`, `clock`, `rng`, `alloc`, `async`).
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

fn run_checker_pass(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    checker_wasm: &[u8],
    fn_name: &str,
    source: &str,
    extra: &[WasmArg<'_>],
) -> Result<SelfHostCheckOutput, RuntimeError> {
    let run_cfg = pass_cfg();
    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let mut args = Vec::with_capacity(2 + extra.len());
    args.push(WasmArg::Bytes(source.as_bytes()));
    args.push(WasmArg::I64Buf(&raw.ast_words));
    args.extend_from_slice(extra);
    let res = run_wasm_args(checker_wasm, fn_name, &args, OutputKind::I64Buf, &run_cfg)?;
    let words = res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime(format!("ir_checker.wasm::{fn_name} returned no buffer"))
    })?;
    decode_check_words(
        source,
        &words,
        (raw.lex_fuel, raw.parse_fuel, res.fuel_consumed),
        raw.total_arena_bytes.saturating_add(res.arena_bytes_used),
        checker_wasm.len(),
    )
}

/// Runs the 3-stage self-hosted WebAssembly pipeline:
/// `source` → `sexpr_lexer.wasm::tokenize` → `sexpr_parser.wasm::parse_tokens` → `ir_checker.wasm::check_module`.
pub fn check_module_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    checker_wasm: &[u8],
    source: &str,
) -> Result<SelfHostCheckOutput, RuntimeError> {
    run_checker_pass(
        lexer_wasm,
        parser_wasm,
        checker_wasm,
        "check_module",
        source,
        &[],
    )
}

/// Runs `ir_checker.wasm::check_complexity` on unlinked `source` with 5 structural ceilings
/// (`[max_params, max_branches, max_loop_depth, max_fn_lines, max_file_lines]`; `<= 0` = default).
pub fn check_complexity_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    checker_wasm: &[u8],
    source: &str,
    limits: [i64; 5],
) -> Result<SelfHostCheckOutput, RuntimeError> {
    let extra = limits.map(WasmArg::Scalar);
    run_checker_pass(
        lexer_wasm,
        parser_wasm,
        checker_wasm,
        "check_complexity",
        source,
        &extra,
    )
}

/// Decodes raw little-endian `i64` words produced by `ir_checker.wasm::check_module`
/// into a structured [`SelfHostCheckOutput`].
pub(crate) fn decode_check_words(
    source: &str,
    words: &[i64],
    fuels: (u64, u64, u64),
    total_arena_bytes: u32,
    checker_wasm_bytes: usize,
) -> Result<SelfHostCheckOutput, RuntimeError> {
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
            message: format_diag_message(code, detail, source),
            detail,
            snippet: format_source_snippet(source, span.line, span.col),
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
        lex_fuel: fuels.0,
        parse_fuel: fuels.1,
        check_fuel: fuels.2,
        total_arena_bytes,
        checker_wasm_bytes,
    })
}
