//! Diagnostic code decoding, formatting, and source-line snippet rendering for `ir_checker.wasm`.

use crate::ir::Span;
use crate::wasm::runtime::RuntimeError;
use crate::wasm::self_host_check::SelfHostDiagCode as C;

const DIAG_META: [(C, &str, &str); 37] = [
    (
        C::ENotModule,
        "E0001",
        "expected single top-level `(module <ns> ...)`",
    ),
    (C::EInvalidNamespace, "E0001", "invalid module namespace"),
    (
        C::EInvalidFn,
        "E0001",
        "invalid or duplicate `(fn <name> ...)` item",
    ),
    (
        C::EInvalidParam,
        "E0001",
        "invalid ownership mode, duplicate parameter, or unknown parameter type",
    ),
    (
        C::EUnknownEffect,
        "E0001",
        "unknown capability in `(eff ...)`",
    ),
    (
        C::EInvalidRet,
        "E0001",
        "missing or invalid return type in `(ret ...)`",
    ),
    (
        C::EMissingBody,
        "E0001",
        "function is missing required `(body ...)`",
    ),
    (C::EMissingEffect, "E0301", ""),
    (
        C::EBreakOutsideLoop,
        "E0110",
        "`(break)` or `(continue)` used outside a loop",
    ),
    (C::EUnresolvedHole, "HOLE", ""),
    (C::EUndefinedVar, "E0101", "undefined variable or constant"),
    (C::ETypeMismatch, "E0102", "type mismatch"),
    (C::EInvalidOp, "E0103", "invalid operand type for operator"),
    (C::EUndefinedFn, "E0104", "call to undefined function"),
    (
        C::EWrongArity,
        "E0105",
        "wrong number of arguments, fields, or bindings",
    ),
    (
        C::EUnknownType,
        "E0106",
        "unknown named struct or enum type",
    ),
    (C::EUnknownField, "E0107", "unknown struct field"),
    (C::EUnknownVariant, "E0108", "unknown enum variant"),
    (
        C::EMissingReturn,
        "E0109",
        "function body does not return on all control-flow paths",
    ),
    (C::ENonExhaustiveMatch, "E0111", ""),
    (
        C::EDuplicateMatchArm,
        "E0112",
        "duplicate variant arm in `(match ...)`",
    ),
    (
        C::EUnreachableMatchArm,
        "E0113",
        "unreachable match arm after wildcard `_`",
    ),
    (
        C::ERedundantWildcard,
        "E0114",
        "redundant wildcard `_` arm: all enum variants are already covered",
    ),
    (
        C::EDuplicateConst,
        "E0120",
        "duplicate or colliding module `(const ...)`",
    ),
    (C::EUseAfterMove, "E0201", "use of linear value after move"),
    (
        C::ERefBorrowViolation,
        "E0202",
        "cannot pass `ref` borrow or `const bytes` as `mut`/`mv`",
    ),
    (
        C::ESetImmutable,
        "E0203",
        "cannot assign with `(set ...)` to immutable binding or `const`",
    ),
    (C::EAliasingConflict, "E0204", ""),
    (C::EEffectInContract, "E0302", ""),
    (
        C::EDuplicateDecl,
        "E0002",
        "duplicate binding, type, field, or variant declaration",
    ),
    (
        C::EArenaEscape,
        "E0205",
        "cannot escape `(arena_scope ...)` via return, outer loop jump, or mutating outer resources/structs",
    ),
    (C::ECapacityExceeded, "E0003", ""),
    (C::EMaxFnParams, "E0401", ""),
    (C::EMaxFnBranches, "E0402", ""),
    (C::EMaxLoopDepth, "E0403", ""),
    (C::EMaxFnLines, "E0404", ""),
    (C::EMaxFileLines, "E0405", ""),
];

const EFF_NAMES: [(i64, &str); 11] = [
    (1, "io"),
    (2, "clock"),
    (4, "rng"),
    (8, "alloc"),
    (16, "async"),
    (32, "fs"),
    (64, "http"),
    (128, "db"),
    (256, "net"),
    (512, "smt"),
    (1024, "wasm"),
];

pub(crate) const fn code_str_for(code: C) -> &'static str {
    let mut i = 0;
    while i < DIAG_META.len() {
        if DIAG_META[i].0 as u8 == code as u8 {
            return DIAG_META[i].1;
        }
        i += 1;
    }
    "E0001"
}

pub(crate) fn decode_span(meta_word: i64) -> Span {
    let bits = u64::from_ne_bytes(meta_word.to_ne_bytes());
    Span {
        line: usize::try_from((bits >> 28) & 0x0FFF_FFFF).unwrap_or(0),
        col: usize::try_from(bits & 0x0FFF_FFFF).unwrap_or(0),
    }
}

pub(crate) fn decode_diag_code(raw: i64) -> Result<C, RuntimeError> {
    usize::try_from(raw - 1)
        .ok()
        .and_then(|i| DIAG_META.get(i).map(|m| m.0))
        .ok_or_else(|| {
            RuntimeError::Wasmtime(format!(
                "unknown diagnostic code {raw} from ir_checker.wasm"
            ))
        })
}

pub(crate) fn decode_effect_mask(mask: i64) -> Vec<String> {
    EFF_NAMES
        .iter()
        .filter(|(b, _)| (mask & b) != 0)
        .map(|(_, n)| (*n).to_owned())
        .collect()
}

fn format_effect_names(mask: i64) -> String {
    let names = decode_effect_mask(mask);
    if names.is_empty() {
        "unknown".to_owned()
    } else {
        names.join(", ")
    }
}

fn slice_packed_span(source: &str, packed: i64) -> Option<&str> {
    if packed <= 0 {
        return None;
    }
    let bits = u64::from_ne_bytes(packed.to_ne_bytes());
    let (start, len) = (
        usize::try_from(bits >> 32).ok()?,
        usize::try_from(bits & 0xFFFF_FFFF).ok()?,
    );
    (len > 0)
        .then(|| source.as_bytes().get(start..start.checked_add(len)?))
        .flatten()
        .and_then(|b| std::str::from_utf8(b).ok())
}

/// Formats a compact source-line + caret excerpt for a 1-based `(line, col)` span.
#[must_use]
pub fn format_source_snippet(source: &str, line: usize, col: usize) -> Option<String> {
    let raw = (line > 0).then(|| source.lines().nth(line - 1)).flatten()?;
    let trimmed = raw.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let indent = raw.chars().count().saturating_sub(trimmed.chars().count());
    let display: String = trimmed.chars().take(120).collect();
    let caret = col
        .saturating_sub(1)
        .saturating_sub(indent)
        .min(display.chars().count());
    Some(format!("  | {display}\n  | {}^", " ".repeat(caret)))
}

pub(crate) fn format_diag_message(code: C, detail: i64, source: &str) -> String {
    if let Some((_, _, msg)) = DIAG_META.iter().find(|m| m.0 == code)
        && !msg.is_empty()
    {
        return (*msg).to_owned();
    }
    match code {
        C::EMissingEffect => format!("operation requires undeclared capability '{}'", format_effect_names(detail)),
        C::EEffectInContract => format!("effectful operation ('{}') is forbidden inside pure contract", format_effect_names(detail)),
        C::EUnresolvedHole => slice_packed_span(source, detail)
            .map_or_else(|| "unresolved typed hole `?name` in body".to_owned(), |h| format!("unresolved typed hole '{h}' in body")),
        C::ENonExhaustiveMatch => slice_packed_span(source, detail)
            .map_or_else(|| "non-exhaustive match: missing enum variant".to_owned(), |v| format!("non-exhaustive match: missing variant '{v}'")),
        C::EAliasingConflict if detail == 1 => {
            "cannot pass `mut`/`mv` argument inside short-circuiting `(and ...)` / `(or ...)` / `(implies ...)` operand".to_owned()
        }
        C::EAliasingConflict => "exclusive aliasing or concurrent `join`/`race` conflict".to_owned(),
        C::ECapacityExceeded => {
            let t = ["functions (max 2048)", "parameters (max 16384)", "constants (max 1024)", "structs (max 32)", "enums (max 32)", "locals (max 1024)"]
                .get(usize::try_from(detail - 1).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or("symbol table");
            format!("compiler capacity exceeded for {t}")
        }
        _ => {
            let bits = u64::from_ne_bytes(detail.to_ne_bytes());
            let (actual, limit) = (bits >> 32, bits & 0xFFFF_FFFF);
            let (what, hint) = match code {
                C::EMaxFnParams => ("function parameters", "group state into a `mut` context struct"),
                C::EMaxFnBranches => ("function decision branches", "split into helpers or flat `(switch ...)`"),
                C::EMaxLoopDepth => ("function loop nesting depth", "extract inner loops into helper functions"),
                C::EMaxFnLines => ("function lines", "decompose into smaller helper functions"),
                C::EMaxFileLines => ("source file lines", "split into private `.trn/<module>/*.trn` files"),
                _ => ("complexity", "decompose into smaller units"),
            };
            format!("{what} ({actual}) exceeds limit {limit} ({hint})")
        }
    }
}
