//! Host runner for Terrane's Stage-1B self-hosted S-expression parser pipeline
//! (`compiler/sexpr_lexer.trn` → `compiler/sexpr_parser.trn`).

use crate::ir::{SExprError, Span};
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args, run_wasm_with_bytes};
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

/// Tokenizes `source` by executing `sexpr_lexer.wasm` inside Wasmtime.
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
    let words = res
        .output_i64s
        .ok_or_else(|| RuntimeError::Wasmtime("self-hosted lexer returned no buffer".to_owned()))?;
    let count = usize::try_from(*words.first().unwrap_or(&-1))
        .map_err(|_| RuntimeError::Wasmtime("invalid lexer token count".to_owned()))?;
    let needed = count
        .checked_mul(2)
        .and_then(|v| v.checked_add(1))
        .ok_or_else(|| RuntimeError::Wasmtime("token count overflow".to_owned()))?;
    if words.len() < needed {
        return Err(RuntimeError::Wasmtime("token buffer truncated".to_owned()));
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
        let (line, col) = (
            usize::try_from((meta >> 28) & 0x0FFF_FFFF).unwrap_or(0),
            usize::try_from(meta & 0x0FFF_FFFF).unwrap_or(0),
        );
        let (start, len) = (
            usize::try_from(span_word >> 32).unwrap_or(usize::MAX),
            usize::try_from(span_word & 0xFFFF_FFFF).unwrap_or(usize::MAX),
        );
        let end = start
            .checked_add(len)
            .ok_or_else(|| RuntimeError::Wasmtime("token span overflow".to_owned()))?;
        let slice = bytes
            .get(start..end)
            .ok_or_else(|| RuntimeError::Wasmtime(format!("token #{k} out of bounds")))?;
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

/// JSON-serializable summary of a two-stage self-hosted `sexpr_lexer` → `sexpr_parser` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseSummary {
    /// Number of top-level S-expression forms.
    pub top_level_forms: usize,
    /// Total AST nodes built in Wasm linear memory.
    pub node_count: usize,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Combined arena bytes used across lexer and parser stages.
    pub total_arena_bytes: u32,
    /// Size of `sexpr_lexer.wasm` in bytes.
    pub lexer_wasm_bytes: usize,
    /// Size of `sexpr_parser.wasm` in bytes.
    pub parser_wasm_bytes: usize,
}

/// Raw metrics and flat AST buffer from `sexpr_lexer.wasm::tokenize` -> `sexpr_parser.wasm::parse_tokens`.
pub(crate) struct RawAstOutput {
    pub(crate) ast_words: Vec<i64>,
    pub(crate) lex_fuel: u64,
    pub(crate) parse_fuel: u64,
    pub(crate) total_arena_bytes: u32,
}

pub(crate) fn lex_and_parse_raw(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    source: &str,
    run_cfg: &RunConfig,
) -> Result<RawAstOutput, RuntimeError> {
    let lex_res = run_wasm_with_bytes(
        lexer_wasm,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        run_cfg,
    )?;
    let tok_words = lex_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_lexer.wasm returned no token buffer".to_owned())
    })?;
    let parse_res = run_wasm_args(
        parser_wasm,
        "parse_tokens",
        &[WasmArg::I64Buf(&tok_words)],
        OutputKind::I64Buf,
        run_cfg,
    )?;
    let ast_words = parse_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_parser.wasm returned no AST buffer".to_owned())
    })?;
    Ok(RawAstOutput {
        ast_words,
        lex_fuel: lex_res.fuel_consumed,
        parse_fuel: parse_res.fuel_consumed,
        total_arena_bytes: lex_res
            .arena_bytes_used
            .saturating_add(parse_res.arena_bytes_used),
    })
}

/// Runs `sexpr_lexer.wasm::tokenize` -> `sexpr_parser.wasm::parse_tokens`, returning
/// `(summary, raw_ast_words)` or a structured [`SExprError`].
pub fn parse_sexpr_summary_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    source: &str,
) -> Result<Result<(ParseSummary, Vec<i64>), SExprError>, RuntimeError> {
    let run_cfg = RunConfig {
        fuel_limit: 400_000_000,
        ..RunConfig::default()
    };
    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let ast_words = raw.ast_words;
    if ast_words.len() < 4 {
        return Err(RuntimeError::Wasmtime(
            "sexpr_parser.wasm returned truncated header".to_owned(),
        ));
    }
    let u = u64::from_ne_bytes(ast_words[1].to_ne_bytes());
    let (line, col) = (
        usize::try_from((u >> 28) & 0x0FFF_FFFF).unwrap_or(1),
        usize::try_from(u & 0x0FFF_FFFF).unwrap_or(1),
    );
    match ast_words[0] {
        1 => return Ok(Err(SExprError::UnexpectedClose { line, col })),
        2 => return Ok(Err(SExprError::UnclosedList { line, col })),
        0 => {}
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "sexpr_parser.wasm unknown status {other}"
            )));
        }
    }
    let node_count = usize::try_from(ast_words[1])
        .map_err(|_| RuntimeError::Wasmtime("sexpr_parser.wasm negative node_count".to_owned()))?;
    let (mut top_level_forms, mut cur) = (0usize, ast_words[2]);
    while let Ok(idx) = usize::try_from(cur)
        && idx < node_count
        && 4 + idx * 4 + 3 < ast_words.len()
        && top_level_forms < node_count
    {
        top_level_forms += 1;
        cur = ast_words[4 + idx * 4 + 3];
    }
    Ok(Ok((
        ParseSummary {
            top_level_forms,
            node_count,
            lex_fuel: raw.lex_fuel,
            parse_fuel: raw.parse_fuel,
            total_arena_bytes: raw.total_arena_bytes,
            lexer_wasm_bytes: lexer_wasm.len(),
            parser_wasm_bytes: parser_wasm.len(),
        },
        ast_words,
    )))
}
