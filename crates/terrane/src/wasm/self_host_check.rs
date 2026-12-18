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

const DIAG_TABLE: [(SelfHostDiagCode, &str); 37] = [
    (SelfHostDiagCode::ENotModule, "E0001"),
    (SelfHostDiagCode::EInvalidNamespace, "E0001"),
    (SelfHostDiagCode::EInvalidFn, "E0001"),
    (SelfHostDiagCode::EInvalidParam, "E0001"),
    (SelfHostDiagCode::EUnknownEffect, "E0001"),
    (SelfHostDiagCode::EInvalidRet, "E0001"),
    (SelfHostDiagCode::EMissingBody, "E0001"),
    (SelfHostDiagCode::EMissingEffect, "E0301"),
    (SelfHostDiagCode::EBreakOutsideLoop, "E0110"),
    (SelfHostDiagCode::EUnresolvedHole, "HOLE"),
    (SelfHostDiagCode::EUndefinedVar, "E0101"),
    (SelfHostDiagCode::ETypeMismatch, "E0102"),
    (SelfHostDiagCode::EInvalidOp, "E0103"),
    (SelfHostDiagCode::EUndefinedFn, "E0104"),
    (SelfHostDiagCode::EWrongArity, "E0105"),
    (SelfHostDiagCode::EUnknownType, "E0106"),
    (SelfHostDiagCode::EUnknownField, "E0107"),
    (SelfHostDiagCode::EUnknownVariant, "E0108"),
    (SelfHostDiagCode::EMissingReturn, "E0109"),
    (SelfHostDiagCode::ENonExhaustiveMatch, "E0111"),
    (SelfHostDiagCode::EDuplicateMatchArm, "E0112"),
    (SelfHostDiagCode::EUnreachableMatchArm, "E0113"),
    (SelfHostDiagCode::ERedundantWildcard, "E0114"),
    (SelfHostDiagCode::EDuplicateConst, "E0120"),
    (SelfHostDiagCode::EUseAfterMove, "E0201"),
    (SelfHostDiagCode::ERefBorrowViolation, "E0202"),
    (SelfHostDiagCode::ESetImmutable, "E0203"),
    (SelfHostDiagCode::EAliasingConflict, "E0204"),
    (SelfHostDiagCode::EEffectInContract, "E0302"),
    (SelfHostDiagCode::EDuplicateDecl, "E0002"),
    (SelfHostDiagCode::EArenaEscape, "E0205"),
    (SelfHostDiagCode::ECapacityExceeded, "E0003"),
    (SelfHostDiagCode::EMaxFnParams, "E0401"),
    (SelfHostDiagCode::EMaxFnBranches, "E0402"),
    (SelfHostDiagCode::EMaxLoopDepth, "E0403"),
    (SelfHostDiagCode::EMaxFnLines, "E0404"),
    (SelfHostDiagCode::EMaxFileLines, "E0405"),
];

impl SelfHostDiagCode {
    /// Returns the stable Terrane error code string (e.g. `"E0102"`, `"E0204"`, `"E0301"`, `"HOLE"`).
    #[must_use]
    pub const fn code_str(self) -> &'static str {
        DIAG_TABLE[self as usize].1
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
        let code = DIAG_TABLE
            .get(usize::from(raw_code.wrapping_sub(1)))
            .map(|(c, _)| *c)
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

const SPEC_HEADER_LEN: usize = 16;

/// Parse error reported by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecError {
    /// Numeric error code (`1..=17`).
    pub code: i64,
    /// 1-based line number where parsing failed.
    pub line: usize,
}

impl SelfHostSpecError {
    /// Returns a concise human-readable description of this error code.
    #[must_use]
    pub fn describe(&self) -> &'static str {
        const MSGS: [&str; 17] = [
            "missing top-level '# <spec_name>' heading",
            "duplicate '# <spec_name>' heading",
            "invalid spec namespace",
            "unclosed fenced code block '```'",
            "duplicate or conflicting Permissions, Limits, Dependencies, Constants, Bindings, or Behavior/Interface/Tests section",
            "invalid or conflicting Permissions directive",
            "invalid, duplicate, or out-of-range/overflow Limits directive",
            "invalid export signature or reserved parameter name 'result'",
            "invalid or misplaced subsection heading",
            "invalid contract bullet or unsafe @file(...) fixture path",
            "invalid Examples Markdown table",
            "invalid Mermaid block (stateDiagram-v2, flowchart, or sequenceDiagram)",
            "invalid Constants bullet",
            "invalid Dependencies, Includes, Entrypoint, or Bindings bullet",
            "invalid Simulate section",
            "invalid Fuzz section",
            "spec record buffer capacity exceeded",
        ];
        usize::try_from(self.code.saturating_sub(1))
            .ok()
            .and_then(|idx| MSGS.get(idx).copied())
            .unwrap_or("spec parse error")
    }
}

/// Summary metrics emitted by `spec_parser.wasm::lint_spec_md` on a valid `VerifiedMark` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostLintSummary {
    /// Parsed `# <name>` module or manifest title.
    pub name: String,
    /// Number of exported function or test signatures (`### ...`).
    pub exports: usize,
    /// Number of executable scenarios.
    pub scenarios: usize,
    /// Number of contract clauses (`Given`, `When`, `Returns`).
    pub contracts: usize,
}

fn run_spec_parser_words(
    wasm: &[u8],
    fn_name: &str,
    src: &str,
    extra: &[i64],
) -> Result<Result<Vec<i64>, SelfHostSpecError>, RuntimeError> {
    let cfg = crate::wasm::runtime::RunConfig {
        fuel_limit: 5_000_000,
        ..crate::wasm::runtime::RunConfig::default()
    };
    let run = crate::wasm::bridge::run_wasm_with_bytes(
        wasm,
        fn_name,
        src.as_bytes(),
        extra,
        OutputKind::I64Buf,
        &cfg,
    )?;
    let words = run.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime(format!("spec_parser::{fn_name} returned no buffer"))
    })?;
    if words.len() < SPEC_HEADER_LEN {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_parser::{fn_name} returned truncated header ({} words)",
            words.len()
        )));
    }
    if words[0] != 0 {
        return Ok(Err(SelfHostSpecError {
            code: words[0],
            line: usize::try_from(words[1]).unwrap_or(1),
        }));
    }
    Ok(Ok(words))
}

/// Runs `spec_parser_wasm::parse_spec_md` and returns its flat 16-word header + 6-word records.
pub fn parse_spec_words_with_wasm(
    spec_parser_wasm: &[u8],
    src: &str,
) -> Result<Result<Vec<i64>, SelfHostSpecError>, RuntimeError> {
    run_spec_parser_words(spec_parser_wasm, "parse_spec_md", src, &[])
}

/// Runs the embedded `spec_parser.wasm::parse_spec_md` on `src`.
pub fn parse_spec_words_self_hosted(
    src: &str,
) -> Result<Result<Vec<i64>, SelfHostSpecError>, RuntimeError> {
    parse_spec_words_with_wasm(
        &crate::wasm::bootstrap::active_seed(crate::wasm::bootstrap::PASS_SPEC_PARSER),
        src,
    )
}

/// Lints `src` using the embedded zero-import `compiler/bootstrap/spec_parser.wasm` module.
pub fn lint_markdown_spec_self_hosted(
    src: &str,
    core_only: bool,
) -> Result<Result<SelfHostLintSummary, SelfHostSpecError>, RuntimeError> {
    let words = match run_spec_parser_words(
        &crate::wasm::bootstrap::active_seed(crate::wasm::bootstrap::PASS_SPEC_PARSER),
        "lint_spec_md",
        src,
        &[i64::from(core_only)],
    )? {
        Ok(w) => w,
        Err(e) => return Ok(Err(e)),
    };
    let (ns, ne) = (
        usize::try_from(words[2]).unwrap_or(0),
        usize::try_from(words[3]).unwrap_or(0),
    );
    let name = src
        .as_bytes()
        .get(ns..ne)
        .and_then(|b| std::str::from_utf8(b).ok())
        .ok_or_else(|| {
            RuntimeError::Wasmtime(format!("invalid name span [{ns}..{ne}] from lint_spec_md"))
        })?
        .to_owned();
    Ok(Ok(SelfHostLintSummary {
        name,
        exports: usize::try_from(words[9]).unwrap_or(0),
        scenarios: usize::try_from(words[12]).unwrap_or(0),
        contracts: usize::try_from(words[14]).unwrap_or(0),
    }))
}
