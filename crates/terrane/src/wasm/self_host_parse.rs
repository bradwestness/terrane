//! Host runner for Terrane's Stage-1B self-hosted S-expression parser pipeline
//! (`compiler/sexpr_lexer.trn` → `compiler/sexpr_parser.trn`).

use crate::ir::SExprError;
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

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
    let unpack = |meta: i64| {
        let u = u64::from_ne_bytes(meta.to_ne_bytes());
        let line = usize::try_from((u >> 28) & 0x0FFF_FFFF).unwrap_or(1);
        let col = usize::try_from(u & 0x0FFF_FFFF).unwrap_or(1);
        (line, col)
    };
    match ast_words[0] {
        1 => {
            let (line, col) = unpack(ast_words[1]);
            return Ok(Err(SExprError::UnexpectedClose { line, col }));
        }
        2 => {
            let (line, col) = unpack(ast_words[1]);
            return Ok(Err(SExprError::UnclosedList { line, col }));
        }
        0 => {}
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "sexpr_parser.wasm returned unknown status {other}"
            )));
        }
    }
    let node_count = usize::try_from(ast_words[1]).map_err(|_| {
        RuntimeError::Wasmtime("sexpr_parser.wasm returned negative node_count".to_owned())
    })?;
    let mut top_level_forms = 0usize;
    let mut cur = ast_words[2];
    while cur >= 0 {
        let idx = usize::try_from(cur).unwrap_or(node_count);
        if idx >= node_count || 4 + idx * 4 + 3 >= ast_words.len() || top_level_forms >= node_count
        {
            break;
        }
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
