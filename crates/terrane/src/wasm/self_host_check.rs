//! Host runner for Terrane's 3-stage self-hosted WebAssembly compiler pipeline:
//! `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `ir_checker.wasm`.

use crate::ir::Span;
use crate::wasm::bridge::{OutputKind, WasmArg, call_cli_bytes, run_wasm_args};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::tlv::{TlvReader, pass_cfg, split_status_frame};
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

const ALL_DIAG_CODES: [SelfHostDiagCode; 37] = [
    SelfHostDiagCode::ENotModule,
    SelfHostDiagCode::EInvalidNamespace,
    SelfHostDiagCode::EInvalidFn,
    SelfHostDiagCode::EInvalidParam,
    SelfHostDiagCode::EUnknownEffect,
    SelfHostDiagCode::EInvalidRet,
    SelfHostDiagCode::EMissingBody,
    SelfHostDiagCode::EMissingEffect,
    SelfHostDiagCode::EBreakOutsideLoop,
    SelfHostDiagCode::EUnresolvedHole,
    SelfHostDiagCode::EUndefinedVar,
    SelfHostDiagCode::ETypeMismatch,
    SelfHostDiagCode::EInvalidOp,
    SelfHostDiagCode::EUndefinedFn,
    SelfHostDiagCode::EWrongArity,
    SelfHostDiagCode::EUnknownType,
    SelfHostDiagCode::EUnknownField,
    SelfHostDiagCode::EUnknownVariant,
    SelfHostDiagCode::EMissingReturn,
    SelfHostDiagCode::ENonExhaustiveMatch,
    SelfHostDiagCode::EDuplicateMatchArm,
    SelfHostDiagCode::EUnreachableMatchArm,
    SelfHostDiagCode::ERedundantWildcard,
    SelfHostDiagCode::EDuplicateConst,
    SelfHostDiagCode::EUseAfterMove,
    SelfHostDiagCode::ERefBorrowViolation,
    SelfHostDiagCode::ESetImmutable,
    SelfHostDiagCode::EAliasingConflict,
    SelfHostDiagCode::EEffectInContract,
    SelfHostDiagCode::EDuplicateDecl,
    SelfHostDiagCode::EArenaEscape,
    SelfHostDiagCode::ECapacityExceeded,
    SelfHostDiagCode::EMaxFnParams,
    SelfHostDiagCode::EMaxFnBranches,
    SelfHostDiagCode::EMaxLoopDepth,
    SelfHostDiagCode::EMaxFnLines,
    SelfHostDiagCode::EMaxFileLines,
];

impl SelfHostDiagCode {
    /// Returns the stable Terrane error code string (e.g. `"E0102"`, `"E0204"`, `"E0301"`, `"HOLE"`).
    #[must_use]
    pub const fn code_str(self) -> &'static str {
        match self {
            Self::ENotModule
            | Self::EInvalidNamespace
            | Self::EInvalidFn
            | Self::EInvalidParam
            | Self::EUnknownEffect
            | Self::EInvalidRet
            | Self::EMissingBody => "E0001",
            Self::EDuplicateDecl => "E0002",
            Self::ECapacityExceeded => "E0003",
            Self::EUndefinedVar => "E0101",
            Self::ETypeMismatch => "E0102",
            Self::EInvalidOp => "E0103",
            Self::EUndefinedFn => "E0104",
            Self::EWrongArity => "E0105",
            Self::EUnknownType => "E0106",
            Self::EUnknownField => "E0107",
            Self::EUnknownVariant => "E0108",
            Self::EMissingReturn => "E0109",
            Self::EBreakOutsideLoop => "E0110",
            Self::ENonExhaustiveMatch => "E0111",
            Self::EDuplicateMatchArm => "E0112",
            Self::EUnreachableMatchArm => "E0113",
            Self::ERedundantWildcard => "E0114",
            Self::EDuplicateConst => "E0120",
            Self::EUseAfterMove => "E0201",
            Self::ERefBorrowViolation => "E0202",
            Self::ESetImmutable => "E0203",
            Self::EAliasingConflict => "E0204",
            Self::EArenaEscape => "E0205",
            Self::EMissingEffect => "E0301",
            Self::EEffectInContract => "E0302",
            Self::EMaxFnParams => "E0401",
            Self::EMaxFnBranches => "E0402",
            Self::EMaxLoopDepth => "E0403",
            Self::EMaxFnLines => "E0404",
            Self::EMaxFileLines => "E0405",
            Self::EUnresolvedHole => "HOLE",
        }
    }
}

/// Formats a compact source-line + caret excerpt for a 1-based `(line, col)` span via `cli.wasm`.
#[must_use]
pub fn format_source_snippet(source: &str, line: usize, col: usize) -> Option<String> {
    let raw = call_cli_bytes(
        "format_source_snippet",
        &[
            WasmArg::Bytes(source.as_bytes()),
            WasmArg::Scalar(i64::try_from(line).unwrap_or(0)),
            WasmArg::Scalar(i64::try_from(col).unwrap_or(0)),
        ],
        50_000_000,
    )
    .ok()?;
    (!raw.is_empty())
        .then(|| String::from_utf8(raw).ok())
        .flatten()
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
/// into a structured [`SelfHostCheckOutput`] via `cli.wasm::format_check_report`.
pub(crate) fn decode_check_words(
    source: &str,
    words: &[i64],
    fuels: (u64, u64, u64),
    total_arena_bytes: u32,
    checker_wasm_bytes: usize,
) -> Result<SelfHostCheckOutput, RuntimeError> {
    let raw = call_cli_bytes(
        "format_check_report",
        &[WasmArg::Bytes(source.as_bytes()), WasmArg::I64Buf(words)],
        100_000_000,
    )?;
    let body =
        split_status_frame("format_check_report", &raw, 0, 1)?.map_err(RuntimeError::Wasmtime)?;
    let mut r = TlvReader::new(body, "format_check_report");
    let ok = r.read_u8()? != 0;
    let fn_count = r.read_u32()?;
    let diag_count = r.read_u32()?;
    let hole_count = r.read_u32()?;
    let contract_count = r.read_u32()?;
    let effects = r.read_str_list()?;
    let stored = r.read_u32()?;
    let mut diagnostics = Vec::with_capacity(stored);
    for _ in 0..stored {
        let raw_code = r.read_u8()?;
        let code = ALL_DIAG_CODES
            .get(usize::from(raw_code.wrapping_sub(1)))
            .copied()
            .ok_or_else(|| {
                RuntimeError::Wasmtime(format!(
                    "unknown diagnostic code {raw_code} from ir_checker.wasm"
                ))
            })?;
        let span = Span {
            line: r.read_u32()?,
            col: r.read_u32()?,
        };
        let detail = r.read_i64()?;
        let message = r.read_str()?;
        let snip = r.read_str()?;
        diagnostics.push(SelfHostDiagnostic {
            code,
            span,
            message,
            detail,
            snippet: (!snip.is_empty()).then_some(snip),
        });
    }
    Ok(SelfHostCheckOutput {
        ok,
        fn_count,
        diag_count,
        hole_count,
        effects,
        contract_count,
        diagnostics,
        lex_fuel: fuels.0,
        parse_fuel: fuels.1,
        check_fuel: fuels.2,
        total_arena_bytes,
        checker_wasm_bytes,
    })
}
