//! Infix expression parser bridge for `.trn.md` contracts and property oracles, backed
//! exclusively by Terrane's self-hosted `compiler/bootstrap/orchestrator.wasm::lower_inline_expr`
//! and `sexpr_lexer.wasm` + `sexpr_parser.wasm`.

use crate::ir::SExpr;
use crate::spec::markdown_helpers::md_err;
use crate::spec::parser::SpecParseError;
use crate::wasm::{lower_inline_expr_self_hosted, parse_sexprs};

/// Parses a single standalone infix expression (used by `.trn.md` contract & fuzz directives).
pub(crate) fn parse_inline_expr(input: &str, base_line: usize) -> Result<SExpr, SpecParseError> {
    let sexpr_src = lower_inline_expr_self_hosted(input)
        .map_err(|e| md_err(base_line, format!("self-hosted inline expr failed: {e}")))?
        .map_err(|msg| md_err(base_line, msg))?;
    let mut parsed = parse_sexprs(&sexpr_src)
        .map_err(|e| md_err(base_line, format!("self-hosted S-expr parse failed: {e}")))?
        .map_err(|e| md_err(base_line, e.to_string()))?;
    if parsed.exprs.len() != 1 {
        return Err(md_err(
            base_line,
            format!(
                "expected single lowered expression, got {}",
                parsed.exprs.len()
            ),
        ));
    }
    Ok(parsed.exprs.remove(0))
}
