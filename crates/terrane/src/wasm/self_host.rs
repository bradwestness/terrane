//! Host runner for Terrane's Stage-1A self-hosted WebAssembly S-expression lexer (`compiler/sexpr_lexer.trn`).

use crate::ir::Span;
use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

/// Token kind produced by the self-hosted Terrane S-expression lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LexTokenKind {
    /// Opening parenthesis `'('`.
    LParen,
    /// Closing parenthesis `')'`.
    RParen,
    /// Identifier, number, keyword, or `?hole` atom.
    Atom,
}

/// Decoded token emitted by `sexpr_lexer.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexToken {
    /// Token category.
    pub kind: LexTokenKind,
    /// Slice of source text covered by this token.
    pub text: String,
    /// 0-based byte offset in source.
    pub start: usize,
    /// Byte length in source.
    pub len: usize,
    /// 1-based line and column span.
    pub span: Span,
}

/// Complete output and resource profile from running the self-hosted Wasm lexer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexRunOutput {
    /// Decoded tokens in source order.
    pub tokens: Vec<LexToken>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
    /// Linear-memory arena bytes used.
    pub arena_bytes_used: u32,
    /// Size of the self-hosted `.wasm` binary in bytes.
    pub wasm_bytes: usize,
}

/// Tokenizes `source` by executing the compiled Terrane `sexpr_lexer.wasm` module inside Wasmtime.
pub fn lex_with_wasm(lexer_wasm: &[u8], source: &str) -> Result<LexRunOutput, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };
    let res = run_wasm_with_bytes(
        lexer_wasm,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &run_cfg,
    )?;

    let words = res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("self-hosted lexer did not return a token buffer".to_owned())
    })?;
    let raw_count = *words.first().ok_or_else(|| {
        RuntimeError::Wasmtime("self-hosted lexer returned empty token buffer".to_owned())
    })?;
    let count = usize::try_from(raw_count).map_err(|_| {
        RuntimeError::Wasmtime(format!("negative token count {raw_count} from lexer"))
    })?;
    let needed_words = count
        .checked_mul(2)
        .and_then(|v| v.checked_add(1))
        .ok_or_else(|| RuntimeError::Wasmtime("token count overflow".to_owned()))?;
    if words.len() < needed_words {
        return Err(RuntimeError::Wasmtime(format!(
            "token buffer truncated: expected at least {needed_words} words, got {}",
            words.len()
        )));
    }

    let bytes = source.as_bytes();
    let mut tokens = Vec::with_capacity(count);
    for k in 0..count {
        let meta = u64::from_ne_bytes(words[1 + k * 2].to_ne_bytes());
        let span_word = u64::from_ne_bytes(words[2 + k * 2].to_ne_bytes());

        let kind = match meta >> 56 {
            1 => LexTokenKind::LParen,
            2 => LexTokenKind::RParen,
            3 => LexTokenKind::Atom,
            other => {
                return Err(RuntimeError::Wasmtime(format!(
                    "unknown token kind tag {other} at index {k}"
                )));
            }
        };
        let line = usize::try_from((meta >> 28) & 0x0FFF_FFFF)
            .map_err(|_| RuntimeError::Wasmtime("line overflow".to_owned()))?;
        let col = usize::try_from(meta & 0x0FFF_FFFF)
            .map_err(|_| RuntimeError::Wasmtime("col overflow".to_owned()))?;
        let start = usize::try_from(span_word >> 32)
            .map_err(|_| RuntimeError::Wasmtime("token start overflow".to_owned()))?;
        let len = usize::try_from(span_word & 0xFFFF_FFFF)
            .map_err(|_| RuntimeError::Wasmtime("token len overflow".to_owned()))?;
        let end = start
            .checked_add(len)
            .ok_or_else(|| RuntimeError::Wasmtime("token span overflow".to_owned()))?;

        let slice = bytes.get(start..end).ok_or_else(|| {
            RuntimeError::Wasmtime(format!(
                "token #{k} slice {start}..{end} out of source bounds ({})",
                bytes.len()
            ))
        })?;
        let text = std::str::from_utf8(slice)
            .map_err(|e| RuntimeError::Wasmtime(format!("invalid UTF-8 in token #{k}: {e}")))?
            .to_owned();

        tokens.push(LexToken {
            kind,
            text,
            start,
            len,
            span: Span { line, col },
        });
    }

    Ok(LexRunOutput {
        tokens,
        fuel_consumed: res.fuel_consumed,
        arena_bytes_used: res.arena_bytes_used,
        wasm_bytes: lexer_wasm.len(),
    })
}
