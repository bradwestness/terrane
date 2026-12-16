//! Host bridge for Terrane's self-hosted `compiler/bootstrap/spec_values.wasm` pass
//! (`.trn.v.md` table/list splitting, typed value TLV parsing, property oracle evaluation,
//! and deterministic xorshift64* range sampling).

use crate::wasm::bridge::{OutputKind, run_wasm_with_raw_bufs};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_SPEC_VALUES, active_seed};
use crate::wasm::self_host_spec::SelfHostMermaidTransition;
use crate::wasm::tlv::{TlvReader, TlvWriter, call_wasm_bytes, pass_cfg, split_status_frame};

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

/// Classified `.trn.v.md` contract bullet returned by `spec_values.wasm::parse_contract_bullet`.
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

/// Classifies a `.trn.v.md` contract bullet via `spec_values.wasm::parse_contract_bullet`.
pub fn parse_contract_bullet_self_hosted(
    bullet: &str,
) -> Result<Result<SelfHostContractDirective, String>, RuntimeError> {
    let payload = match call_framed("parse_contract_bullet", &[], &[bullet.as_bytes()], &[])? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&payload, "parse_contract_bullet");
    let kind = r.read_u8()?;
    match kind {
        1 | 2 => {
            let s = String::from_utf8(r.rest().to_vec())
                .map_err(|_| RuntimeError::Wasmtime("bad UTF-8 in contract bullet".to_owned()))?;
            Ok(Ok(if kind == 1 {
                SelfHostContractDirective::Requires(s)
            } else {
                SelfHostContractDirective::Ensures(s)
            }))
        }
        3 => Ok(Ok(SelfHostContractDirective::ParamDoc {
            name: r.read_str()?,
            desc: r.read_str()?,
        })),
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
    let mut w = TlvWriter::with_capacity(4 + param_names.len() * 12);
    w.push_str_list(param_names);
    let params_tlv = w.into_vec();
    let payload = match call_framed(
        "parse_table_header",
        &[],
        &[row.as_bytes(), &params_tlv],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&payload, "parse_table_header");
    let count = r.read_u32()?;
    let mut cols = Vec::with_capacity(count);
    for _ in 0..count {
        let kind = r.read_u8()?;
        let idx = r.read_u16()?;
        let col = match kind {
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
    let mut w = TlvWriter::with_capacity(4 + int_consts.len() * 16);
    w.push_int_consts(int_consts);
    let consts_tlv = w.into_vec();
    let payload = match call_framed(
        "parse_simulate_heading",
        &[],
        &[heading.as_bytes(), &consts_tlv],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&payload, "parse_simulate_heading");
    let seeds = u32::try_from(r.read_u32()?)
        .map_err(|_| RuntimeError::Wasmtime("parse_simulate_heading seeds overflow".to_owned()))?;
    let seed_start = r.read_u64()?;
    r.expect_eof()?;
    Ok(Ok((seeds, seed_start)))
}

/// Parses a `Simulate` rule bullet via `spec_values.wasm::parse_simulate_bullet`.
pub fn parse_simulate_bullet_self_hosted(
    bullet: &str,
    expected_callee: &str,
) -> Result<Result<SelfHostSimulateBullet, String>, RuntimeError> {
    let payload = match call_framed(
        "parse_simulate_bullet",
        &[],
        &[bullet.as_bytes(), expected_callee.as_bytes()],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&payload, "parse_simulate_bullet");
    let op_tag = r.read_u8()?;
    let args = r.read_str_list()?;
    let rhs = r.read_str()?;
    Ok(Ok(SelfHostSimulateBullet { op_tag, args, rhs }))
}

/// Parses a `### State Machine` metadata bullet via `spec_values.wasm::parse_sm_bullet`.
pub fn parse_sm_bullet_self_hosted(
    bullet: &str,
) -> Result<Result<SelfHostSmBullet, String>, RuntimeError> {
    let payload = match call_framed("parse_sm_bullet", &[], &[bullet.as_bytes()], &[])? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&payload, "parse_sm_bullet");
    let kind = r.read_u8()?;
    let ident = String::from_utf8(r.rest().to_vec())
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
    let mut tw = TlvWriter::with_capacity(4 + terminals.len() * 12);
    tw.push_str_list(terminals);
    let terms_tlv = tw.into_vec();
    let mut ew = TlvWriter::with_capacity(4 + edges.len() * 32);
    ew.push_u32(edges.len());
    for (from, to, ev) in edges {
        ew.push_u32_str(from);
        ew.push_u32_str(to);
        ew.push_u32_str(ev);
    }
    let edges_tlv = ew.into_vec();
    let prefix = [
        i64::try_from(param_count).unwrap_or(i64::MAX),
        i64::from(has_diagram),
    ];
    let rest = match call_framed(
        "validate_sm_transitions",
        &prefix,
        &[&terms_tlv, &edges_tlv],
        &[],
    )? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(&rest, "validate_sm_transitions");
    let count = r.read_u32()?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let from = r.read_str()?;
        let event = r.read_str()?;
        let to = r.read_str()?;
        out.push(SelfHostMermaidTransition { from, to, event });
    }
    Ok(Ok(out))
}
