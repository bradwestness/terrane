//! Host bridge for the Stage 3B self-hosted policy ceiling & Plate call-graph tree-shaker
//! (`compiler/plate_linker.trn` -> `plate_linker.wasm`).

use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args};
use crate::wasm::runtime::{RunConfig, RuntimeError, run_wasm};
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::self_host_smt::SmtMode;
use crate::wasm::tlv::pass_cfg;
use serde::{Deserialize, Serialize};

/// Monotonic `_plate.trn.v.md` ceiling composition result from `plate_linker.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostPolicyResult {
    /// Bitmask of policy violation categories (`0` = no violations).
    pub violation_mask: u64,
    /// Exact number of policy violations (matches Stage-0 Rust `violations.len()`).
    pub violation_count: usize,
    /// Tightened `cap_flags` word (`has_allowlist | (allow << 1) | (deny << 17)`).
    pub effective_cap_flags: i64,
    /// Whether the tightened effective policy has an explicit allowlist.
    pub effective_has_allowlist: bool,
    /// Tightened effective allowed capability bitmask.
    pub effective_allow_mask: u16,
    /// Tightened effective denied capability bitmask.
    pub effective_deny_mask: u16,
    /// Tightened `max_wasm_bytes` ceiling (`None` if unset).
    pub effective_max_wasm_bytes: Option<usize>,
    /// Tightened `max_arena_bytes` ceiling (`None` if unset).
    pub effective_max_arena_bytes: Option<u32>,
    /// Tightened `max_fuel` ceiling (`None` if unset).
    pub effective_max_fuel: Option<u64>,
    /// Tightened SMT arithmetic proof mode (`unbounded`, `checked`, `bv`).
    pub effective_smt_mode: SmtMode,
    /// Whether the tightened effective policy has an explicit SMT mode.
    pub effective_smt_mode_explicit: bool,
    /// Bitmask of child capabilities that violated the ancestor policy.
    pub offending_cap_mask: u16,
    /// Bitmask of budget/complexity fields (`1=wasm, 2=arena, 4=fuel, 8=smt_mode, 16=params, 32=branches, 64=loop_depth, 128=fn_lines, 256=file_lines`) that violated ancestor ceilings.
    pub offending_budget_mask: u16,
    /// Tightened `max_fn_params` ceiling (`None` if unset).
    pub effective_max_fn_params: Option<u32>,
    /// Tightened `max_fn_branches` ceiling (`None` if unset).
    pub effective_max_fn_branches: Option<u32>,
    /// Tightened `max_loop_depth` ceiling (`None` if unset).
    pub effective_max_loop_depth: Option<u32>,
    /// Tightened `max_fn_lines` ceiling (`None` if unset).
    pub effective_max_fn_lines: Option<u32>,
    /// Tightened `max_file_lines` ceiling (`None` if unset).
    pub effective_max_file_lines: Option<u32>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
}

/// Capability-attenuated call-graph tree-shaker output from `plate_linker.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostTreeShakeOutput {
    /// Status code (`0 = OK`, `1 = ERR_CAP_ATTENUATION`, `2 = ERR_INVALID_EDGE`).
    pub status: i64,
    /// Number of reachable dependency functions (`>= local_count`).
    pub reachable_dep_count: usize,
    /// First dependency function ID violating capability attenuation (`None` on OK).
    pub violating_fn: Option<usize>,
    /// Bitmask of forbidden capabilities on `violating_fn`.
    pub disallowed_cap_mask: u16,
    /// Reachability flag per function (`0..fn_count`).
    pub reachable: Vec<bool>,
    /// Tightest propagated 16-bit capability allow mask per function (`0..fn_count`).
    pub effective_allow: Vec<u16>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
}

/// Checks `module_eff_mask` against packed `cap_flags` using `plate_linker.wasm::check_module_caps`.
/// Returns bitmask of forbidden capabilities (`0` = OK).
pub fn check_module_caps_with_wasm(
    plate_linker_wasm: &[u8],
    cap_flags: i64,
    module_eff_mask: u16,
) -> Result<u16, RuntimeError> {
    let run = run_wasm(
        plate_linker_wasm,
        "check_module_caps",
        &[cap_flags, i64::from(module_eff_mask)],
        &RunConfig::default(),
    )?;
    let val = run
        .return_value
        .as_deref()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| RuntimeError::Wasmtime("invalid check_module_caps return".to_owned()))?;
    Ok(val)
}

/// Applies ancestor policy header `policy_hdr` onto `child_hdr` via `plate_linker.wasm`.
pub fn apply_policy_ceiling_with_wasm(
    plate_linker_wasm: &[u8],
    policy_hdr: &[i64],
    child_hdr: &[i64],
) -> Result<SelfHostPolicyResult, RuntimeError> {
    let run = run_wasm_args(
        plate_linker_wasm,
        "apply_policy_ceiling",
        &[WasmArg::I64Buf(policy_hdr), WasmArg::I64Buf(child_hdr)],
        OutputKind::I64Buf,
        &RunConfig::default(),
    )?;
    let words = run.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("apply_policy_ceiling returned no i64 buffer".to_owned())
    })?;
    if words.len() < 8 {
        return Err(RuntimeError::Wasmtime(format!(
            "apply_policy_ceiling returned truncated output ({} words)",
            words.len()
        )));
    }
    let eff_flags = words[2];
    let eff_u64 = u64::try_from(eff_flags).unwrap_or(0);
    let opt_u32 = |idx: usize| {
        words
            .get(idx)
            .copied()
            .filter(|&w| w >= 0)
            .map(|w| u32::try_from(w).unwrap_or(u32::MAX))
    };
    Ok(SelfHostPolicyResult {
        violation_mask: u64::try_from(words[0]).unwrap_or(0),
        violation_count: usize::try_from(words[1]).unwrap_or(0),
        effective_cap_flags: eff_flags,
        effective_has_allowlist: (eff_u64 & 1) != 0,
        effective_allow_mask: u16::try_from((eff_u64 >> 1) & 0xFFFF).unwrap_or(0),
        effective_deny_mask: u16::try_from((eff_u64 >> 17) & 0xFFFF).unwrap_or(0),
        effective_max_wasm_bytes: (words[3] >= 0).then(|| usize::try_from(words[3]).unwrap_or(0)),
        effective_max_arena_bytes: (words[4] >= 0).then(|| u32::try_from(words[4]).unwrap_or(0)),
        effective_max_fuel: (words[5] >= 0).then(|| u64::try_from(words[5]).unwrap_or(0)),
        effective_smt_mode: SmtMode::from_bits(eff_u64 >> 33),
        effective_smt_mode_explicit: ((eff_u64 >> 35) & 1) != 0,
        offending_cap_mask: u16::try_from(words[6]).unwrap_or(0),
        offending_budget_mask: u16::try_from(words[7]).unwrap_or(0),
        effective_max_fn_params: opt_u32(8),
        effective_max_fn_branches: opt_u32(9),
        effective_max_loop_depth: opt_u32(10),
        effective_max_fn_lines: opt_u32(11),
        effective_max_file_lines: opt_u32(12),
        fuel_consumed: run.fuel_consumed,
    })
}

/// Detects whether a directed Plate include graph has a cycle via `plate_linker.wasm`.
pub fn detect_plate_cycle_with_wasm(
    plate_linker_wasm: &[u8],
    node_count: usize,
    edges: &[(usize, usize)],
) -> Result<bool, RuntimeError> {
    let nc = i64::try_from(node_count)
        .map_err(|_| RuntimeError::Wasmtime("node_count exceeds i64".to_owned()))?;
    let mut flat = Vec::with_capacity(edges.len() * 2);
    for &(u, v) in edges {
        flat.push(
            i64::try_from(u)
                .map_err(|_| RuntimeError::Wasmtime("edge u exceeds i64".to_owned()))?,
        );
        flat.push(
            i64::try_from(v)
                .map_err(|_| RuntimeError::Wasmtime("edge v exceeds i64".to_owned()))?,
        );
    }
    let run = run_wasm_args(
        plate_linker_wasm,
        "detect_plate_cycle",
        &[WasmArg::Scalar(nc), WasmArg::I64Buf(&flat)],
        OutputKind::Scalar,
        &RunConfig::default(),
    )?;
    Ok(run.return_i64 != 0)
}

/// Runs capability-attenuated call-graph tree-shaking via `plate_linker.wasm::tree_shake_graph`.
pub fn tree_shake_graph_with_wasm(
    plate_linker_wasm: &[u8],
    fn_count: usize,
    local_count: usize,
    fn_effs: &[u16],
    edges: &[(usize, usize, Option<u16>)],
) -> Result<SelfHostTreeShakeOutput, RuntimeError> {
    let fc = i64::try_from(fn_count)
        .map_err(|_| RuntimeError::Wasmtime("fn_count exceeds i64".to_owned()))?;
    let lc = i64::try_from(local_count)
        .map_err(|_| RuntimeError::Wasmtime("local_count exceeds i64".to_owned()))?;
    let effs_i64: Vec<i64> = fn_effs.iter().map(|&m| i64::from(m)).collect();
    let mut flat_edges = Vec::with_capacity(edges.len() * 3);
    for &(u, v, allow) in edges {
        flat_edges.push(
            i64::try_from(u)
                .map_err(|_| RuntimeError::Wasmtime("edge u exceeds i64".to_owned()))?,
        );
        flat_edges.push(
            i64::try_from(v)
                .map_err(|_| RuntimeError::Wasmtime("edge v exceeds i64".to_owned()))?,
        );
        flat_edges.push(allow.map_or(-1, i64::from));
    }
    let run = run_wasm_args(
        plate_linker_wasm,
        "tree_shake_graph",
        &[
            WasmArg::Scalar(fc),
            WasmArg::Scalar(lc),
            WasmArg::I64Buf(&effs_i64),
            WasmArg::I64Buf(&flat_edges),
        ],
        OutputKind::I64Buf,
        &RunConfig::default(),
    )?;
    let words = run.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("tree_shake_graph returned no i64 buffer".to_owned())
    })?;
    let expected_len = 4 + fn_count * 2;
    if words.len() < expected_len {
        return Err(RuntimeError::Wasmtime(format!(
            "tree_shake_graph returned {} words, expected {expected_len}",
            words.len()
        )));
    }
    let reachable = words[4..4 + fn_count].iter().map(|&w| w != 0).collect();
    let effective_allow = words[4 + fn_count..expected_len]
        .iter()
        .map(|&w| u16::try_from(w).unwrap_or(0))
        .collect();
    Ok(SelfHostTreeShakeOutput {
        status: words[0],
        reachable_dep_count: usize::try_from(words[1]).unwrap_or(0),
        violating_fn: (words[2] >= 0).then(|| usize::try_from(words[2]).unwrap_or(0)),
        disallowed_cap_mask: u16::try_from(words[3]).unwrap_or(0),
        reachable,
        effective_allow,
        fuel_consumed: run.fuel_consumed,
    })
}

fn run_linker_ast_utf8(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    plate_linker_wasm: &[u8],
    fn_name: &str,
    source: &str,
    extra: Option<&[u8]>,
) -> Result<String, RuntimeError> {
    let ast = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &pass_cfg())?.ast_words;
    let mut args = vec![WasmArg::Bytes(source.as_bytes()), WasmArg::I64Buf(&ast)];
    if let Some(b) = extra {
        args.push(WasmArg::Bytes(b));
    }
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(plate_linker_wasm, fn_name, &args, OutputKind::Bytes, &cfg)?
        .output_bytes
        .unwrap_or_default();
    String::from_utf8(raw)
        .map_err(|e| RuntimeError::Wasmtime(format!("plate_linker::{fn_name} invalid UTF-8: {e}")))
}

/// Collects `(fn_name, callee_name)` pairs from `source` using `sexpr_lexer` -> `sexpr_parser` ->
/// `plate_linker.wasm::collect_module_callees`.
pub fn collect_module_callees_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    plate_linker_wasm: &[u8],
    source: &str,
) -> Result<Vec<(String, String)>, RuntimeError> {
    let text = run_linker_ast_utf8(
        lexer_wasm,
        parser_wasm,
        plate_linker_wasm,
        "collect_module_callees",
        source,
        None,
    )?;
    Ok(text
        .lines()
        .filter_map(|l| {
            l.split_once('\t')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
        })
        .collect())
}

/// Rewrites a dependency `.trn` module under namespace `ns` using `sexpr_lexer` -> `sexpr_parser`
/// -> `plate_linker.wasm::rewrite_dep_module`.
pub fn rewrite_dep_module_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    plate_linker_wasm: &[u8],
    source: &str,
    ns: &str,
) -> Result<String, RuntimeError> {
    let out = run_linker_ast_utf8(
        lexer_wasm,
        parser_wasm,
        plate_linker_wasm,
        "rewrite_dep_module",
        source,
        Some(ns.as_bytes()),
    )?;
    if out.is_empty() {
        return Err(RuntimeError::Wasmtime(format!(
            "plate_linker::rewrite_dep_module returned empty output for '{ns}'"
        )));
    }
    Ok(out)
}
