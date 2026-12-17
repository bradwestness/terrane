//! Host runner for Terrane's 3-stage self-hosted WebAssembly compiler pipeline:
//! `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `ir_checker.wasm`.

use crate::ir::Span;
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args};
use crate::wasm::runtime::RuntimeError;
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
}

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
            Self::EArenaEscape => "E0205",
            Self::ECapacityExceeded => "E0003",
            Self::EMissingEffect => "E0301",
            Self::EEffectInContract => "E0302",
            Self::EBreakOutsideLoop => "E0110",
            Self::EUnresolvedHole => "HOLE",
            Self::EUndefinedVar => "E0101",
            Self::ETypeMismatch => "E0102",
            Self::EInvalidOp => "E0103",
            Self::EUndefinedFn => "E0104",
            Self::EWrongArity => "E0105",
            Self::EUnknownType => "E0106",
            Self::EUnknownField => "E0107",
            Self::EUnknownVariant => "E0108",
            Self::EMissingReturn => "E0109",
            Self::ENonExhaustiveMatch => "E0111",
            Self::EDuplicateMatchArm => "E0112",
            Self::EUnreachableMatchArm => "E0113",
            Self::ERedundantWildcard => "E0114",
            Self::EDuplicateConst => "E0120",
            Self::EUseAfterMove => "E0201",
            Self::ERefBorrowViolation => "E0202",
            Self::ESetImmutable => "E0203",
            Self::EAliasingConflict => "E0204",
        }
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

/// Formats a compact source-line + caret excerpt for a 1-based `(line, col)` span.
#[must_use]
pub fn format_source_snippet(source: &str, line: usize, col: usize) -> Option<String> {
    if line == 0 {
        return None;
    }
    let raw = source.lines().nth(line - 1)?;
    let trimmed_start = raw.trim_start();
    if trimmed_start.is_empty() {
        return None;
    }
    let indent_chars = raw
        .chars()
        .count()
        .saturating_sub(trimmed_start.chars().count());
    let display: String = trimmed_start.chars().take(120).collect();
    let max_caret = display.chars().count();
    let caret_offset = col
        .saturating_sub(1)
        .saturating_sub(indent_chars)
        .min(max_caret);
    Some(format!("  | {display}\n  | {}^", " ".repeat(caret_offset)))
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

/// Runs the 3-stage self-hosted WebAssembly pipeline:
/// `source` → `sexpr_lexer.wasm::tokenize` → `sexpr_parser.wasm::parse_tokens` → `ir_checker.wasm::check_module`.
pub fn check_module_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    checker_wasm: &[u8],
    source: &str,
) -> Result<SelfHostCheckOutput, RuntimeError> {
    let run_cfg = pass_cfg();
    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let check_res = run_wasm_args(
        checker_wasm,
        "check_module",
        &[
            WasmArg::Bytes(source.as_bytes()),
            WasmArg::I64Buf(&raw.ast_words),
        ],
        OutputKind::I64Buf,
        &run_cfg,
    )?;
    let words = check_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("ir_checker.wasm did not return report buffer".to_owned())
    })?;
    decode_check_words(
        source,
        &words,
        (raw.lex_fuel, raw.parse_fuel, check_res.fuel_consumed),
        raw.total_arena_bytes
            .saturating_add(check_res.arena_bytes_used),
        checker_wasm.len(),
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

fn decode_span(meta_word: i64) -> Span {
    let bits = u64::from_ne_bytes(meta_word.to_ne_bytes());
    let line = usize::try_from((bits >> 28) & 0x0FFF_FFFF).unwrap_or(0);
    let col = usize::try_from(bits & 0x0FFF_FFFF).unwrap_or(0);
    Span { line, col }
}

fn slice_packed_span(source: &str, packed: i64) -> Option<&str> {
    if packed <= 0 {
        return None;
    }
    let bits = u64::from_ne_bytes(packed.to_ne_bytes());
    let start = usize::try_from(bits >> 32).ok()?;
    let len = usize::try_from(bits & 0xFFFF_FFFF).ok()?;
    if len == 0 {
        return None;
    }
    let end = start.checked_add(len)?;
    std::str::from_utf8(source.as_bytes().get(start..end)?).ok()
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
        11 => Ok(SelfHostDiagCode::EUndefinedVar),
        12 => Ok(SelfHostDiagCode::ETypeMismatch),
        13 => Ok(SelfHostDiagCode::EInvalidOp),
        14 => Ok(SelfHostDiagCode::EUndefinedFn),
        15 => Ok(SelfHostDiagCode::EWrongArity),
        16 => Ok(SelfHostDiagCode::EUnknownType),
        17 => Ok(SelfHostDiagCode::EUnknownField),
        18 => Ok(SelfHostDiagCode::EUnknownVariant),
        19 => Ok(SelfHostDiagCode::EMissingReturn),
        20 => Ok(SelfHostDiagCode::ENonExhaustiveMatch),
        21 => Ok(SelfHostDiagCode::EDuplicateMatchArm),
        22 => Ok(SelfHostDiagCode::EUnreachableMatchArm),
        23 => Ok(SelfHostDiagCode::ERedundantWildcard),
        24 => Ok(SelfHostDiagCode::EDuplicateConst),
        25 => Ok(SelfHostDiagCode::EUseAfterMove),
        26 => Ok(SelfHostDiagCode::ERefBorrowViolation),
        27 => Ok(SelfHostDiagCode::ESetImmutable),
        28 => Ok(SelfHostDiagCode::EAliasingConflict),
        29 => Ok(SelfHostDiagCode::EEffectInContract),
        30 => Ok(SelfHostDiagCode::EDuplicateDecl),
        31 => Ok(SelfHostDiagCode::EArenaEscape),
        32 => Ok(SelfHostDiagCode::ECapacityExceeded),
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
    if (mask & 32) != 0 {
        out.push("fs".to_owned());
    }
    if (mask & 64) != 0 {
        out.push("http".to_owned());
    }
    if (mask & 128) != 0 {
        out.push("db".to_owned());
    }
    if (mask & 256) != 0 {
        out.push("net".to_owned());
    }
    if (mask & 512) != 0 {
        out.push("smt".to_owned());
    }
    if (mask & 1024) != 0 {
        out.push("wasm".to_owned());
    }
    out
}

fn format_effect_names(mask: i64) -> String {
    let names = decode_effect_mask(mask);
    if names.is_empty() {
        "unknown".to_owned()
    } else {
        names.join(", ")
    }
}

fn format_diag_message(code: SelfHostDiagCode, detail: i64, source: &str) -> String {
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
            format!(
                "operation requires undeclared capability '{}'",
                format_effect_names(detail)
            )
        }
        SelfHostDiagCode::EBreakOutsideLoop => {
            "`(break)` or `(continue)` used outside a loop".to_owned()
        }
        SelfHostDiagCode::EUnresolvedHole => match slice_packed_span(source, detail) {
            Some(hole) => format!("unresolved typed hole '{hole}' in body"),
            None => "unresolved typed hole `?name` in body".to_owned(),
        },
        SelfHostDiagCode::EUndefinedVar => "undefined variable or constant".to_owned(),
        SelfHostDiagCode::ETypeMismatch => "type mismatch".to_owned(),
        SelfHostDiagCode::EInvalidOp => "invalid operand type for operator".to_owned(),
        SelfHostDiagCode::EUndefinedFn => "call to undefined function".to_owned(),
        SelfHostDiagCode::EWrongArity => {
            "wrong number of arguments, fields, or bindings".to_owned()
        }
        SelfHostDiagCode::EUnknownType => "unknown named struct or enum type".to_owned(),
        SelfHostDiagCode::EUnknownField => "unknown struct field".to_owned(),
        SelfHostDiagCode::EUnknownVariant => "unknown enum variant".to_owned(),
        SelfHostDiagCode::EMissingReturn => {
            "function body does not return on all control-flow paths".to_owned()
        }
        SelfHostDiagCode::ENonExhaustiveMatch => match slice_packed_span(source, detail) {
            Some(variant) => format!("non-exhaustive match: missing variant '{variant}'"),
            None => "non-exhaustive match: missing enum variant".to_owned(),
        },
        SelfHostDiagCode::EDuplicateMatchArm => "duplicate variant arm in `(match ...)`".to_owned(),
        SelfHostDiagCode::EUnreachableMatchArm => {
            "unreachable match arm after wildcard `_`".to_owned()
        }
        SelfHostDiagCode::ERedundantWildcard => {
            "redundant wildcard `_` arm: all enum variants are already covered".to_owned()
        }
        SelfHostDiagCode::EDuplicateConst => {
            "duplicate or colliding module `(const ...)`".to_owned()
        }
        SelfHostDiagCode::EUseAfterMove => "use of linear value after move".to_owned(),
        SelfHostDiagCode::ERefBorrowViolation => {
            "cannot pass `ref` borrow or `const bytes` as `mut`/`mv`".to_owned()
        }
        SelfHostDiagCode::ESetImmutable => {
            "cannot assign with `(set ...)` to immutable binding or `const`".to_owned()
        }
        SelfHostDiagCode::EAliasingConflict => {
            if detail == 1 {
                "cannot pass `mut`/`mv` argument inside short-circuiting `(and ...)` / `(or ...)` / `(implies ...)` operand".to_owned()
            } else {
                "exclusive aliasing or concurrent `join`/`race` conflict".to_owned()
            }
        }
        SelfHostDiagCode::EEffectInContract => {
            format!(
                "effectful operation ('{}') is forbidden inside pure contract",
                format_effect_names(detail)
            )
        }
        SelfHostDiagCode::EDuplicateDecl => {
            "duplicate binding, type, field, or variant declaration".to_owned()
        }
        SelfHostDiagCode::EArenaEscape => {
            "cannot escape `(arena_scope ...)` via return, outer loop jump, or mutating outer resources/structs".to_owned()
        }
        SelfHostDiagCode::ECapacityExceeded => {
            let table = match detail {
                1 => "functions (max 2048)",
                2 => "parameters (max 16384)",
                3 => "constants (max 1024)",
                4 => "structs (max 32)",
                5 => "enums (max 32)",
                6 => "locals (max 1024)",
                _ => "symbol table",
            };
            format!("compiler capacity exceeded for {table}")
        }
    }
}
