//! Host bridge for Terrane's self-hosted `compiler/bootstrap/spec_values.wasm` pass
//! (`.trn.md` table/list splitting, typed value TLV parsing, property oracle evaluation,
//! and deterministic xorshift64* range sampling).

use crate::bootstrap::BOOTSTRAP_SPEC_VALUES_WASM;
use crate::bridge::{BytesRunResult, CompiledWasm, OutputKind, run_compiled_with_raw_bufs};
use crate::runtime::{RunConfig, RuntimeError};
use std::sync::OnceLock;

static SPEC_VALUES_MOD: OnceLock<Result<CompiledWasm, String>> = OnceLock::new();

fn call_spec_values(
    fn_name: &str,
    prefix: &[i64],
    inputs: &[&[u8]],
    extra: &[i64],
    kind: OutputKind,
) -> Result<BytesRunResult, RuntimeError> {
    let compiled = match SPEC_VALUES_MOD.get_or_init(|| {
        CompiledWasm::compile(BOOTSTRAP_SPEC_VALUES_WASM).map_err(|e| e.to_string())
    }) {
        Ok(m) => m,
        Err(msg) => return Err(RuntimeError::Wasmtime(msg.clone())),
    };
    let bufs: Vec<(&[u8], u32)> = inputs
        .iter()
        .map(|s| {
            u32::try_from(s.len())
                .map(|l| (*s, l))
                .map_err(|_| RuntimeError::Wasmtime(format!("spec_values::{fn_name} input > u32")))
        })
        .collect::<Result<_, _>>()?;
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };
    run_compiled_with_raw_bufs(compiled, fn_name, prefix, &bufs, extra, kind, &cfg)
}

fn call_framed(
    fn_name: &str,
    inputs: &[&[u8]],
    extra: &[i64],
) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    let bytes = call_spec_values(fn_name, &[], inputs, extra, OutputKind::Bytes)?
        .output_bytes
        .ok_or_else(|| {
            RuntimeError::Wasmtime(format!("spec_values::{fn_name} returned no bytes"))
        })?;
    let Some((&tag, rest)) = bytes.split_first() else {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_values::{fn_name} empty output"
        )));
    };
    match tag {
        0 => Ok(Err(String::from_utf8(rest.to_vec()).map_err(|e| {
            RuntimeError::Wasmtime(format!("spec_values::{fn_name} bad UTF-8: {e}"))
        })?)),
        1 => Ok(Ok(rest.to_vec())),
        _ => Err(RuntimeError::Wasmtime(format!(
            "spec_values::{fn_name} bad status {tag}"
        ))),
    }
}

fn decode_string_list(fn_name: &str, data: &[u8]) -> Result<Vec<String>, RuntimeError> {
    let err = |msg: &str| RuntimeError::Wasmtime(format!("spec_values::{fn_name}: {msg}"));
    let hdr = data.get(..4).ok_or_else(|| err("truncated count"))?;
    let count = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
    let mut pos = 4usize;
    let mut out = Vec::with_capacity(count.min((data.len() - pos) / 4));
    for _ in 0..count {
        let len_end = pos.checked_add(4).ok_or_else(|| err("offset overflow"))?;
        let ls = data.get(pos..len_end).ok_or_else(|| err("truncated len"))?;
        let len = u32::from_le_bytes([ls[0], ls[1], ls[2], ls[3]]) as usize;
        let item_end = len_end
            .checked_add(len)
            .ok_or_else(|| err("item overflow"))?;
        let bytes = data
            .get(len_end..item_end)
            .ok_or_else(|| err("truncated item"))?;
        out.push(
            std::str::from_utf8(bytes)
                .map_err(|_| err("invalid UTF-8"))?
                .to_owned(),
        );
        pos = item_end;
    }
    if pos != data.len() {
        return Err(err("trailing bytes"));
    }
    Ok(out)
}

/// Splits a Markdown table row `| a | b |` via `spec_values.wasm::split_table_row`.
pub fn split_table_row_self_hosted(
    line: &str,
) -> Result<Result<Vec<String>, String>, RuntimeError> {
    match call_framed("split_table_row", &[line.as_bytes()], &[])? {
        Ok(payload) => Ok(Ok(decode_string_list("split_table_row", &payload)?)),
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
    match call_framed("split_top_level", &[src.as_bytes()], &extra)? {
        Ok(payload) => Ok(Ok(decode_string_list("split_top_level", &payload)?)),
        Err(msg) => Ok(Err(msg)),
    }
}

/// Parses a signed 64-bit decimal or `0x` hex integer literal via `spec_values.wasm::parse_int_val`.
pub fn parse_int_val_self_hosted(raw: &str) -> Result<Option<i64>, RuntimeError> {
    let words = call_spec_values(
        "parse_int_val",
        &[],
        &[raw.as_bytes()],
        &[],
        OutputKind::I64Buf,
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

/// Parses a `.trn.md` typed scenario value into a TLV byte stream via `spec_values.wasm::parse_value_tlv`.
pub fn parse_value_tlv_self_hosted(raw: &str) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    call_framed("parse_value_tlv", &[raw.as_bytes()], &[])
}

/// Evaluates a canonical prefix S-expression property oracle via `spec_values.wasm::eval_oracle_sexpr`.
pub fn eval_oracle_sexpr_self_hosted(
    expr_sexpr: &str,
    var_name: &str,
    var_val: i64,
) -> Result<Result<i64, String>, RuntimeError> {
    let inputs = [expr_sexpr.as_bytes(), var_name.as_bytes()];
    match call_framed("eval_oracle_sexpr", &inputs, &[var_val])? {
        Ok(p) if p.len() == 8 => Ok(Ok(i64::from_le_bytes([
            p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7],
        ]))),
        Ok(_) => Err(RuntimeError::Wasmtime(
            "spec_values::eval_oracle_sexpr bad i64".to_owned(),
        )),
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
    call_spec_values("sample_range", &prefix, &[], &[], OutputKind::I64Buf)?
        .output_i64s
        .ok_or_else(|| {
            RuntimeError::Wasmtime("spec_values::sample_range returned no buf".to_owned())
        })
}
