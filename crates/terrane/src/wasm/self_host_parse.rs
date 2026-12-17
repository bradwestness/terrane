//! Host runner for Terrane's Stage-1B self-hosted S-expression parser pipeline
//! (`compiler/sexpr_lexer.trn` → `compiler/sexpr_parser.trn`).

use crate::ir::Span;
use crate::ir::sexpr::{SExpr, SExprError};
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

/// Metrics and decoded S-expression AST from running the two-stage self-hosted Wasm pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseRunOutput {
    /// Parsed top-level S-expression trees.
    pub exprs: Vec<SExpr>,
    /// Total AST nodes allocated in the flat arena.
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

/// JSON-serializable summary of [`ParseRunOutput`] for CLI inspection.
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

impl ParseRunOutput {
    /// Converts this run output into a JSON-serializable [`ParseSummary`].
    #[must_use]
    pub fn summary(&self) -> ParseSummary {
        ParseSummary {
            top_level_forms: self.exprs.len(),
            node_count: self.node_count,
            lex_fuel: self.lex_fuel,
            parse_fuel: self.parse_fuel,
            total_arena_bytes: self.total_arena_bytes,
            lexer_wasm_bytes: self.lexer_wasm_bytes,
            parser_wasm_bytes: self.parser_wasm_bytes,
        }
    }
}

/// Raw metrics and flat AST buffer from `sexpr_lexer.wasm::tokenize` -> `sexpr_parser.wasm::parse_tokens`.
pub(crate) struct RawAstOutput {
    pub(crate) ast_words: Vec<i64>,
    pub(crate) lex_fuel: u64,
    pub(crate) parse_fuel: u64,
    pub(crate) total_arena_bytes: u32,
}

/// Runs `sexpr_lexer.wasm::tokenize` followed by `sexpr_parser.wasm::parse_tokens`,
/// returning the raw flat AST word buffer and combined fuel/arena metrics.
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
        RuntimeError::Wasmtime("sexpr_lexer.wasm did not return token buffer".to_owned())
    })?;

    let parse_res = run_wasm_args(
        parser_wasm,
        "parse_tokens",
        &[WasmArg::I64Buf(&tok_words)],
        OutputKind::I64Buf,
        run_cfg,
    )?;
    let ast_words = parse_res.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_parser.wasm did not return AST buffer".to_owned())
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

/// Runs the two-stage self-hosted WebAssembly pipeline:
/// `source` -> `sexpr_lexer.wasm::tokenize` -> `sexpr_parser.wasm::parse_tokens` -> `Vec<SExpr>`.
pub fn parse_sexprs_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    source: &str,
) -> Result<Result<ParseRunOutput, SExprError>, RuntimeError> {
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

    let status = ast_words[0];
    match status {
        1 => {
            let span = decode_span(ast_words[1]);
            return Ok(Err(SExprError::UnexpectedClose {
                line: span.line,
                col: span.col,
            }));
        }
        2 => {
            let span = decode_span(ast_words[1]);
            return Ok(Err(SExprError::UnclosedList {
                line: span.line,
                col: span.col,
            }));
        }
        0 => {}
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "sexpr_parser.wasm returned error status {other}"
            )));
        }
    }

    let node_count = usize::try_from(ast_words[1]).map_err(|_| {
        RuntimeError::Wasmtime(format!("invalid negative node_count {}", ast_words[1]))
    })?;
    let needed = node_count
        .checked_mul(4)
        .and_then(|v| v.checked_add(4))
        .ok_or_else(|| RuntimeError::Wasmtime("AST node_count overflow".to_owned()))?;
    if ast_words.len() < needed {
        return Err(RuntimeError::Wasmtime(format!(
            "AST buffer truncated: expected at least {needed} words, got {}",
            ast_words.len()
        )));
    }

    let mut visited = vec![false; node_count];
    let exprs = decode_sibling_chain(
        ast_words[2],
        &ast_words,
        node_count,
        source.as_bytes(),
        &mut visited,
    )?;

    Ok(Ok(ParseRunOutput {
        exprs,
        node_count,
        lex_fuel: raw.lex_fuel,
        parse_fuel: raw.parse_fuel,
        total_arena_bytes: raw.total_arena_bytes,
        lexer_wasm_bytes: lexer_wasm.len(),
        parser_wasm_bytes: parser_wasm.len(),
    }))
}

fn decode_span(meta_word: i64) -> Span {
    let bits = u64::from_ne_bytes(meta_word.to_ne_bytes());
    let line = usize::try_from((bits >> 28) & 0x0FFF_FFFF).unwrap_or(0);
    let col = usize::try_from(bits & 0x0FFF_FFFF).unwrap_or(0);
    Span { line, col }
}

fn decode_sibling_chain(
    head: i64,
    words: &[i64],
    node_count: usize,
    src: &[u8],
    visited: &mut [bool],
) -> Result<Vec<SExpr>, RuntimeError> {
    let mut out = Vec::new();
    let mut cur = head;
    while cur >= 0 {
        let id = usize::try_from(cur)
            .map_err(|_| RuntimeError::Wasmtime(format!("invalid node id {cur}")))?;
        if id >= node_count {
            return Err(RuntimeError::Wasmtime(format!(
                "node id {id} out of bounds ({node_count})"
            )));
        }
        if visited[id] {
            return Err(RuntimeError::Wasmtime(format!(
                "cycle detected in flat AST at node {id}"
            )));
        }
        visited[id] = true;

        let base = 4 + id * 4;
        let meta = u64::from_ne_bytes(words[base].to_ne_bytes());
        let span_word = u64::from_ne_bytes(words[base + 1].to_ne_bytes());
        let first_child = words[base + 2];
        let next_sibling = words[base + 3];
        let span = decode_span(words[base]);

        match meta >> 56 {
            1 => {
                let children = decode_sibling_chain(first_child, words, node_count, src, visited)?;
                out.push(SExpr::List(children, span));
            }
            3 => {
                let start = usize::try_from(span_word >> 32)
                    .map_err(|_| RuntimeError::Wasmtime("atom start overflow".to_owned()))?;
                let len = usize::try_from(span_word & 0xFFFF_FFFF)
                    .map_err(|_| RuntimeError::Wasmtime("atom len overflow".to_owned()))?;
                let end = start
                    .checked_add(len)
                    .ok_or_else(|| RuntimeError::Wasmtime("atom span overflow".to_owned()))?;
                let slice = src.get(start..end).ok_or_else(|| {
                    RuntimeError::Wasmtime(format!(
                        "atom slice {start}..{end} out of source bounds ({})",
                        src.len()
                    ))
                })?;
                let text = std::str::from_utf8(slice)
                    .map_err(|e| RuntimeError::Wasmtime(format!("invalid UTF-8 atom: {e}")))?
                    .to_owned();
                out.push(SExpr::Atom(text, span));
            }
            other => {
                return Err(RuntimeError::Wasmtime(format!(
                    "unknown AST node kind {other} at node {id}"
                )));
            }
        }
        cur = next_sibling;
    }
    Ok(out)
}
