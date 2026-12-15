//! Property oracle evaluation and deterministic range sampling backed exclusively by
//! `compiler/bootstrap/spec_values.wasm`.

use terrane_ir::{SExpr, format_expr};
use terrane_wasm::{eval_oracle_sexpr_self_hosted, sample_range_self_hosted};

pub(crate) fn eval_i64(expr: &SExpr, var: Option<(&str, i64)>) -> Result<i64, String> {
    let (var_name, var_val) = var.unwrap_or(("", 0));
    let sexpr = format_expr(expr);
    eval_oracle_sexpr_self_hosted(&sexpr, var_name, var_val)
        .map_err(|e| format!("self-hosted property oracle failed: {e}"))?
}

pub(crate) fn sample_range(lo: i64, hi: i64, count: u32, seed: u64) -> Result<Vec<i64>, String> {
    sample_range_self_hosted(lo, hi, count, seed)
        .map_err(|e| format!("self-hosted range sampler failed: {e}"))
}
