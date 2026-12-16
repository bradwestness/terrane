//! Host bridge for Terrane's self-hosted `compiler/bootstrap/spec_values.wasm` pass
//! (`.trn.md` table/list splitting, typed value TLV parsing, property oracle evaluation,
//! and deterministic xorshift64* range sampling).

use crate::wasm::bootstrap::BOOTSTRAP_SPEC_VALUES_WASM;
use crate::wasm::bridge::{BytesRunResult, OutputKind, run_wasm_with_raw_bufs};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_spec::SelfHostMermaidTransition;

fn call_spec_values(
    fn_name: &str,
    prefix: &[i64],
    inputs: &[&[u8]],
    extra: &[i64],
    kind: OutputKind,
) -> Result<BytesRunResult, RuntimeError> {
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
    run_wasm_with_raw_bufs(
        BOOTSTRAP_SPEC_VALUES_WASM,
        fn_name,
        prefix,
        &bufs,
        extra,
        kind,
        &cfg,
    )
}

fn call_framed(
    fn_name: &str,
    inputs: &[&[u8]],
    extra: &[i64],
) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    call_framed_prefix(fn_name, &[], inputs, extra)
}

fn call_framed_prefix(
    fn_name: &str,
    prefix: &[i64],
    inputs: &[&[u8]],
    extra: &[i64],
) -> Result<Result<Vec<u8>, String>, RuntimeError> {
    let bytes = call_spec_values(fn_name, prefix, inputs, extra, OutputKind::Bytes)?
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

/// Classified `.trn.md` contract bullet returned by `spec_values.wasm::parse_contract_bullet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfHostContractDirective {
    /// `Given` / `Requires` precondition expression text.
    Requires(String),
    /// `Returns` / `Always returns` / `Ensures` postcondition expression text.
    Ensures(String),
    /// `Param` / `Parameter` docstring entry.
    ParamDoc {
        /// Parameter name.
        name: String,
        /// Parameter description text.
        desc: String,
    },
}

/// Table column classification returned by `spec_values.wasm::parse_table_header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfHostTableCol {
    /// Parameter column at the given index.
    Param(usize),
    /// `returns` / `result` assertion column.
    Returns,
    /// `stdout` assertion column.
    Stdout,
    /// `seed` column.
    Seed,
}

/// Parsed `### Simulate` rule bullet returned by `spec_values.wasm::parse_simulate_bullet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostSimulateBullet {
    /// Comparison operator tag (`1=Eq, 2=Ne, 3=Lt, 4=Le, 5=Gt, 6=Ge`).
    pub op_tag: u8,
    /// Raw argument cell strings.
    pub args: Vec<String>,
    /// Raw right-hand expected value string.
    pub rhs: String,
}

/// Parsed `### State Machine` metadata bullet returned by `spec_values.wasm::parse_sm_bullet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfHostSmBullet {
    /// `- Terminal check: <fn>`
    TerminalCheck(String),
    /// `- Accepted: <Variant>`
    Accepted(String),
    /// `- Rejected: <Variant>`
    Rejected(String),
}

fn read_u32_slice(data: &[u8], pos: &mut usize, ctx: &str) -> Result<usize, RuntimeError> {
    let end = pos
        .checked_add(4)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: offset overflow")))?;
    let s = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated u32")))?;
    *pos = end;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

fn read_str_slice(data: &[u8], pos: &mut usize, ctx: &str) -> Result<String, RuntimeError> {
    let len = read_u32_slice(data, pos, ctx)?;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: length overflow")))?;
    let bytes = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated string")))?;
    *pos = end;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| RuntimeError::Wasmtime(format!("{ctx}: invalid UTF-8")))
}

fn encode_str_list(items: &[&str]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + items.len() * 12);
    buf.extend_from_slice(&u32::try_from(items.len()).unwrap_or(u32::MAX).to_le_bytes());
    for s in items {
        buf.extend_from_slice(&u32::try_from(s.len()).unwrap_or(u32::MAX).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }
    buf
}

fn encode_int_consts(int_consts: &[(&str, i64)]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + int_consts.len() * 16);
    buf.extend_from_slice(
        &u32::try_from(int_consts.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    for (name, val) in int_consts {
        buf.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(&val.to_le_bytes());
    }
    buf
}

/// Classifies a `.trn.md` contract bullet via `spec_values.wasm::parse_contract_bullet`.
pub fn parse_contract_bullet_self_hosted(
    bullet: &str,
) -> Result<Result<SelfHostContractDirective, String>, RuntimeError> {
    let payload = match call_framed("parse_contract_bullet", &[bullet.as_bytes()], &[])? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let Some((&kind, rest)) = payload.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_values::parse_contract_bullet empty".to_owned(),
        ));
    };
    match kind {
        1 => Ok(Ok(SelfHostContractDirective::Requires(
            String::from_utf8(rest.to_vec())
                .map_err(|_| RuntimeError::Wasmtime("bad UTF-8 in requires".to_owned()))?,
        ))),
        2 => Ok(Ok(SelfHostContractDirective::Ensures(
            String::from_utf8(rest.to_vec())
                .map_err(|_| RuntimeError::Wasmtime("bad UTF-8 in ensures".to_owned()))?,
        ))),
        3 => {
            let mut pos = 0usize;
            let name = read_str_slice(rest, &mut pos, "parse_contract_bullet")?;
            let desc = read_str_slice(rest, &mut pos, "parse_contract_bullet")?;
            Ok(Ok(SelfHostContractDirective::ParamDoc { name, desc }))
        }
        _ => Err(RuntimeError::Wasmtime(format!(
            "spec_values::parse_contract_bullet unknown kind {kind}"
        ))),
    }
}

/// Parses and validates a Markdown example table header via `spec_values.wasm::parse_table_header`.
pub fn parse_table_header_self_hosted(
    row: &str,
    param_names: &[&str],
) -> Result<Result<Vec<SelfHostTableCol>, String>, RuntimeError> {
    let params_tlv = encode_str_list(param_names);
    let payload = match call_framed("parse_table_header", &[row.as_bytes(), &params_tlv], &[])? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut pos = 0usize;
    let count = read_u32_slice(&payload, &mut pos, "parse_table_header")?;
    let mut cols = Vec::with_capacity(count);
    for _ in 0..count {
        let entry = payload
            .get(pos..pos + 3)
            .ok_or_else(|| RuntimeError::Wasmtime("parse_table_header truncated".to_owned()))?;
        pos += 3;
        let idx = usize::from(u16::from_le_bytes([entry[1], entry[2]]));
        let col = match entry[0] {
            1 => SelfHostTableCol::Param(idx),
            2 => SelfHostTableCol::Returns,
            3 => SelfHostTableCol::Stdout,
            4 => SelfHostTableCol::Seed,
            k => {
                return Err(RuntimeError::Wasmtime(format!(
                    "parse_table_header unknown col kind {k}"
                )));
            }
        };
        cols.push(col);
    }
    Ok(Ok(cols))
}

/// Parses a `Simulate (...)` heading via `spec_values.wasm::parse_simulate_heading`.
pub fn parse_simulate_heading_self_hosted(
    heading: &str,
    int_consts: &[(&str, i64)],
) -> Result<Result<(u32, u64), String>, RuntimeError> {
    let consts_tlv = encode_int_consts(int_consts);
    let payload = match call_framed(
        "parse_simulate_heading",
        &[heading.as_bytes(), &consts_tlv],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    if payload.len() != 12 {
        return Err(RuntimeError::Wasmtime(
            "parse_simulate_heading bad length".to_owned(),
        ));
    }
    let seeds = u32::from_le_bytes(payload[0..4].try_into().unwrap_or([0; 4]));
    let seed_start = u64::from_le_bytes(payload[4..12].try_into().unwrap_or([0; 8]));
    Ok(Ok((seeds, seed_start)))
}

/// Parses a `Simulate` rule bullet via `spec_values.wasm::parse_simulate_bullet`.
pub fn parse_simulate_bullet_self_hosted(
    bullet: &str,
    expected_callee: &str,
) -> Result<Result<SelfHostSimulateBullet, String>, RuntimeError> {
    let payload = match call_framed(
        "parse_simulate_bullet",
        &[bullet.as_bytes(), expected_callee.as_bytes()],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let Some((&op_tag, rest)) = payload.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "parse_simulate_bullet empty".to_owned(),
        ));
    };
    let mut pos = 0usize;
    let count = read_u32_slice(rest, &mut pos, "parse_simulate_bullet")?;
    let mut args = Vec::with_capacity(count);
    for _ in 0..count {
        args.push(read_str_slice(rest, &mut pos, "parse_simulate_bullet")?);
    }
    let rhs = read_str_slice(rest, &mut pos, "parse_simulate_bullet")?;
    Ok(Ok(SelfHostSimulateBullet { op_tag, args, rhs }))
}

/// Parses a `### State Machine` metadata bullet via `spec_values.wasm::parse_sm_bullet`.
pub fn parse_sm_bullet_self_hosted(
    bullet: &str,
) -> Result<Result<SelfHostSmBullet, String>, RuntimeError> {
    let payload = match call_framed("parse_sm_bullet", &[bullet.as_bytes()], &[])? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let Some((&kind, rest)) = payload.split_first() else {
        return Err(RuntimeError::Wasmtime("parse_sm_bullet empty".to_owned()));
    };
    let ident = String::from_utf8(rest.to_vec())
        .map_err(|_| RuntimeError::Wasmtime("parse_sm_bullet bad UTF-8".to_owned()))?;
    match kind {
        1 => Ok(Ok(SelfHostSmBullet::TerminalCheck(ident))),
        2 => Ok(Ok(SelfHostSmBullet::Accepted(ident))),
        3 => Ok(Ok(SelfHostSmBullet::Rejected(ident))),
        _ => Err(RuntimeError::Wasmtime(format!(
            "parse_sm_bullet unknown kind {kind}"
        ))),
    }
}

/// Validates & expands `### State Machine` transitions via `spec_values.wasm::validate_sm_transitions`.
pub fn validate_sm_transitions_self_hosted(
    param_count: usize,
    has_diagram: bool,
    terminals: &[&str],
    edges: &[(&str, &str, &str)],
) -> Result<Result<Vec<SelfHostMermaidTransition>, String>, RuntimeError> {
    let terms_tlv = encode_str_list(terminals);
    let mut edges_tlv = Vec::with_capacity(4 + edges.len() * 32);
    edges_tlv.extend_from_slice(&u32::try_from(edges.len()).unwrap_or(u32::MAX).to_le_bytes());
    for (from, to, ev) in edges {
        for s in [from, to, ev] {
            edges_tlv.extend_from_slice(&u32::try_from(s.len()).unwrap_or(u32::MAX).to_le_bytes());
            edges_tlv.extend_from_slice(s.as_bytes());
        }
    }
    let prefix = [
        i64::try_from(param_count).unwrap_or(i64::MAX),
        i64::from(has_diagram),
    ];
    let rest = match call_framed_prefix(
        "validate_sm_transitions",
        &prefix,
        &[&terms_tlv, &edges_tlv],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut pos = 0usize;
    let count = read_u32_slice(&rest, &mut pos, "validate_sm_transitions")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let from = read_str_slice(&rest, &mut pos, "validate_sm_transitions")?;
        let event = read_str_slice(&rest, &mut pos, "validate_sm_transitions")?;
        let to = read_str_slice(&rest, &mut pos, "validate_sm_transitions")?;
        out.push(SelfHostMermaidTransition { from, to, event });
    }
    Ok(Ok(out))
}
