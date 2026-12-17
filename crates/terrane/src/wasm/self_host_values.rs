//! Host bridge for Terrane's self-hosted `compiler/bootstrap/spec_values.wasm` pass
//! (`.trn.v.md` table/list splitting, typed value TLV parsing, property oracle evaluation,
//! and deterministic xorshift64* range sampling).

use crate::wasm::bridge::{OutputKind, run_wasm_with_raw_bufs};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_SPEC_VALUES, active_seed};
use crate::wasm::tlv::{TlvReader, call_wasm_bytes, pass_cfg, split_status_frame};

fn call_framed(
    fn_name: &str,
    prefix: &[i64],
    inputs: &[&[u8]],
    extra: &[i64],
) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    let raw = call_wasm_bytes(
        &active_seed(PASS_SPEC_VALUES),
        fn_name,
        prefix,
        inputs,
        extra,
    )?;
    Ok(split_status_frame(fn_name, &raw, 1, 0)?.map(<[u8]>::to_vec))
}

fn decode_str_list(fn_name: &str, data: &[u8]) -> Result<Vec<String>, RuntimeError> {
    let mut r = TlvReader::new(data, fn_name);
    let out = r.read_str_list()?;
    r.expect_eof()?;
    Ok(out)
}

/// Splits a Markdown table row `| a | b |` via `spec_values.wasm::split_table_row`.
pub fn split_table_row_self_hosted(
    line: &str,
) -> Result<Result<Vec<String>, String>, RuntimeError> {
    match call_framed("split_table_row", &[], &[line.as_bytes()], &[])? {
        Ok(payload) => Ok(Ok(decode_str_list("split_table_row", &payload)?)),
        Err(msg) => Ok(Err(msg)),
    }
}

/// Splits `src` on ASCII `delim` at nesting depth 0 via `spec_values.wasm::split_top_level`.
pub fn split_top_level_self_hosted(
    src: &str,
    delim: u8,
    keep_empty_tail: bool,
) -> Result<Result<Vec<String>, String>, RuntimeError> {
    if !delim.is_ascii() {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_values::split_top_level requires ASCII delimiter (0..=127), got {delim}"
        )));
    }
    let extra = [i64::from(delim), i64::from(keep_empty_tail)];
    match call_framed("split_top_level", &[], &[src.as_bytes()], &extra)? {
        Ok(payload) => Ok(Ok(decode_str_list("split_top_level", &payload)?)),
        Err(msg) => Ok(Err(msg)),
    }
}

/// Parses a signed 64-bit decimal or `0x` hex integer literal via `spec_values.wasm::parse_int_val`.
pub fn parse_int_val_self_hosted(raw: &str) -> Result<Option<i64>, RuntimeError> {
    let len = u32::try_from(raw.len())
        .map_err(|_| RuntimeError::Wasmtime("parse_int_val input > u32".to_owned()))?;
    let words = run_wasm_with_raw_bufs(
        &active_seed(PASS_SPEC_VALUES),
        "parse_int_val",
        &[],
        &[(raw.as_bytes(), len)],
        &[],
        OutputKind::I64Buf,
        &pass_cfg(),
    )?
    .output_i64s
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_values::parse_int_val returned no buf".to_owned())
    })?;
    if words.len() != 2 {
        return Err(RuntimeError::Wasmtime(
            "spec_values::parse_int_val bad length".to_owned(),
        ));
    }
    Ok((words[0] != 0).then_some(words[1]))
}

/// Parses a `.trn.v.md` typed scenario value into a TLV byte stream via `spec_values.wasm::parse_value_tlv`.
pub fn parse_value_tlv_self_hosted(raw: &str) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    call_framed("parse_value_tlv", &[], &[raw.as_bytes()], &[])
}

/// Evaluates a canonical prefix S-expression property oracle via `spec_values.wasm::eval_oracle_sexpr`.
pub fn eval_oracle_sexpr_self_hosted(
    expr_sexpr: &str,
    var_name: &str,
    var_val: i64,
) -> Result<Result<i64, String>, RuntimeError> {
    let inputs = [expr_sexpr.as_bytes(), var_name.as_bytes()];
    match call_framed("eval_oracle_sexpr", &[], &inputs, &[var_val])? {
        Ok(p) => {
            let mut r = TlvReader::new(&p, "eval_oracle_sexpr");
            let v = r.read_i64()?;
            r.expect_eof()?;
            Ok(Ok(v))
        }
        Err(msg) => Ok(Err(msg)),
    }
}

/// Generates deterministic range samples via `spec_values.wasm::sample_range`.
pub fn sample_range_self_hosted(
    lo: i64,
    hi: i64,
    count: u32,
    seed: u64,
) -> Result<Vec<i64>, RuntimeError> {
    if lo > hi {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_values::sample_range requires lo <= hi, got {lo}..={hi}"
        )));
    }
    if count > 100_000 {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_values::sample_range requires count <= 100000, got {count}"
        )));
    }
    let prefix = [
        lo,
        hi,
        i64::from(count),
        i64::from_ne_bytes(seed.to_ne_bytes()),
    ];
    run_wasm_with_raw_bufs(
        &active_seed(PASS_SPEC_VALUES),
        "sample_range",
        &prefix,
        &[],
        &[],
        OutputKind::I64Buf,
        &pass_cfg(),
    )?
    .output_i64s
    .ok_or_else(|| RuntimeError::Wasmtime("spec_values::sample_range returned no buf".to_owned()))
}
