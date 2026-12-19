//! Wasmtime host bridge over self-hosted scenario, budget-stress, and `## Expect Failure`
//! runners in `cli.wasm`, plus ancestor Plate search-root discovery.

use crate::ir::Module;
use crate::spec::plate::{PLATE_FILENAME, dir_trn_files};
use crate::spec::policy::{
    ancestor_plate_files, decode_verify_failures, effects_to_mask, pack_cap_flags,
};
use crate::spec::verify::{VerifyConfig, VerifyFailure, VerifyReport};
use crate::spec::{Budget, ExpectFailure, Spec};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, SmtMode, WasmArg};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SCENARIO_CLI_FUEL: u64 = 10_000_000_000;
const CLI_SCENARIO_CAP_MASK: u16 = 2047;

/// Infers Plate dependency and fixture search roots from `spec_path`'s ancestors.
#[must_use]
pub fn infer_plate_search_roots(spec_path: &Path, extra_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = extra_roots.to_vec();
    let mut push = |p: &Path| {
        if !roots.iter().any(|r| r == p) {
            roots.push(p.to_path_buf());
        }
    };
    let abs = fs::canonicalize(spec_path).unwrap_or_else(|_| spec_path.to_path_buf());
    for anc in abs.ancestors().skip(1) {
        if anc.file_name().and_then(|n| n.to_str()) == Some("plates") {
            push(anc);
        }
        if anc.join(PLATE_FILENAME).is_file() {
            push(anc);
            if let Some(parent) = anc.parent() {
                push(parent);
            }
        }
    }
    roots
}
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ScenarioMetrics {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}
fn invoke_runner(
    fn_name: &str,
    wasm: Option<&[u8]>,
    req_tlv: &[u8],
    module: Option<&Module>,
    fixture_roots: &[PathBuf],
    stage: &str,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let cfg = RunConfig {
        fuel_limit: SCENARIO_CLI_FUEL,
        allowed_effects_mask: Some(CLI_SCENARIO_CAP_MASK),
        wasm_exec_typed_module: module.map(|m| Arc::new(m.clone())),
        fs_host_mounts: fixture_roots
            .iter()
            .take(64)
            .enumerate()
            .map(|(i, r)| (format!("fix{i}"), r.clone()))
            .collect(),
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        ..RunConfig::default()
    };
    let mut args = Vec::with_capacity(2);
    if let Some(w) = wasm {
        args.push(WasmArg::Bytes(w));
    }
    args.push(WasmArg::Bytes(req_tlv));
    let raw = match crate::wasm::call_cli_raw(fn_name, &args, &cfg) {
        Ok(bytes) => bytes,
        Err(e) => {
            failures.push(VerifyFailure::new(stage, e.to_string()));
            return ScenarioMetrics::default();
        }
    };
    let mut r = TlvReader::new(&raw, fn_name);
    if !matches!(r.read_u8(), Ok(0)) {
        let msg = r
            .read_str()
            .unwrap_or_else(|_| "unknown runner error".to_owned());
        failures.push(VerifyFailure::new(stage, format!("{fn_name}: {msg}")));
        return ScenarioMetrics::default();
    }
    let Ok(passed) = r.read_u32() else {
        return ScenarioMetrics::default();
    };
    let peak_fuel = r.read_u64().unwrap_or(0);
    let peak_arena_bytes = u32::try_from(r.read_u32().unwrap_or(0)).unwrap_or(u32::MAX);
    decode_verify_failures(&mut r, failures);
    ScenarioMetrics {
        passed,
        peak_fuel,
        peak_arena_bytes,
    }
}
fn push_budget_hdr(w: &mut TlvWriter, b: &Budget) {
    w.push_u64(
        b.max_fuel
            .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000)),
    );
    w.push_i64(
        b.max_fuel
            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
    );
    w.push_i64(b.max_arena_bytes.map_or(-1, i64::from));
}
pub(crate) fn run_all_scenarios(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    property_seed: u64,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    if spec.scenario_count == 0 && spec.auto_test_exports.is_empty() {
        return ScenarioMetrics::default();
    }
    let default_roots = [PathBuf::from(".")];
    let roots = if fixture_roots.is_empty() {
        &default_roots[..]
    } else {
        fixture_roots
    };
    let mut deps_w = TlvWriter::with_capacity(64);
    deps_w.push_u32(spec.deps.len());
    for dep in &spec.deps {
        deps_w.push_u32_str(&dep.plate);
        deps_w.push_u8(u8::from(dep.allow.is_some()));
        deps_w.push_u16_raw(dep.allow.as_ref().map_or(0, effects_to_mask));
    }
    let mut auto_w = TlvWriter::with_capacity(32);
    auto_w.push_str_list(&spec.auto_test_exports);
    let sc_tlv = if spec.scenarios_tlv.is_empty() {
        &[0u8; 4][..]
    } else {
        &spec.scenarios_tlv
    };
    let src = crate::ir::format_module(module);
    let mod_meta = crate::wasm::call_cli_bytes(
        "encode_scenario_module_meta",
        &[WasmArg::Bytes(src.as_bytes())],
        500_000_000,
    )
    .unwrap_or_else(|_| vec![0u8; 8]);
    let mut w = TlvWriter::with_capacity(512 + sc_tlv.len());
    push_budget_hdr(&mut w, &spec.budget);
    w.push_u64(property_seed);
    w.push_i64(pack_cap_flags(&spec.capabilities));
    w.push_u32_str(&spec.name);
    w.push_u32_bytes(&deps_w.into_vec());
    w.push_u32_bytes(&mod_meta);
    w.push_u32_bytes(&auto_w.into_vec());
    w.push_u32(roots.len().min(64));
    w.push_u32_bytes(sc_tlv);
    invoke_runner(
        "run_all_spec_scenarios",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        roots,
        "scenario",
        failures,
    )
}
pub(crate) fn run_extremal_budget_stress(
    budget: &Budget,
    exports_tlv: &[u8],
    module: &Module,
    wasm: &[u8],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    if budget.max_fuel.is_none() && budget.max_arena_bytes.is_none() {
        return ScenarioMetrics::default();
    }
    let mut w = TlvWriter::with_capacity(32 + exports_tlv.len());
    push_budget_hdr(&mut w, budget);
    w.push_u32_bytes(exports_tlv);
    invoke_runner(
        "run_budget_stress_exports",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        &[],
        "budget",
        failures,
    )
}
/// Per-subject Core 0.3 federation evidence metadata attached to [`VerifyReport`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerifyEvidenceMeta {
    /// Packed capability policy bitmask (`pack_cap_flags`).
    pub cap_flags: i64,
    /// Effective overflow mode (`0=checked`, `1=unbounded`, `2=bv`).
    pub overflow_code: u8,
    /// Effective Wasm/arena/fuel limits (`-1` if unset).
    pub limits: [i64; 3],
    /// `true` iff mandatory checks passed and evidence is eligible for federation trust.
    pub eligible: bool,
    /// Checked local source and ancestor manifest file paths hashed into `checked_inputs`.
    pub checked_files: Vec<PathBuf>,
}

pub(crate) const fn smt_mode_ov_code(m: SmtMode) -> u8 {
    match m {
        SmtMode::Checked => 0,
        SmtMode::Int => 1,
        SmtMode::Bv64 => 2,
    }
}

pub(crate) fn build_evidence_meta(
    spec: &Spec,
    cfg: &VerifyConfig,
    passed: bool,
) -> VerifyEvidenceMeta {
    let smt = cfg
        .smt_mode
        .or(spec.budget.smt_mode)
        .unwrap_or(SmtMode::Int);
    let mut checked_files = match cfg.local_source_path.as_deref() {
        Some(p) if p.is_dir() => dir_trn_files(p).unwrap_or_default(),
        Some(p) if p.is_file() => vec![p.to_path_buf()],
        _ => Vec::new(),
    };
    if let Some(dir) = cfg.spec_path.as_deref().and_then(Path::parent) {
        checked_files.extend(ancestor_plate_files(dir));
    }
    let b = &spec.budget;
    let lim = |v: Option<u64>| v.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX));
    VerifyEvidenceMeta {
        cap_flags: pack_cap_flags(&spec.capabilities),
        overflow_code: smt_mode_ov_code(smt),
        limits: [
            lim(b.max_wasm_bytes.map(|v| v as u64)),
            b.max_arena_bytes.map_or(-1, i64::from),
            lim(b.max_fuel),
        ],
        eligible: passed,
        checked_files,
    }
}
/// Evaluates an `## Expect Failure` contract against a [`VerifyReport`] via `cli.wasm`.
#[must_use]
pub fn eval_expect_failure(exp: &ExpectFailure, rep: &VerifyReport) -> (bool, Vec<VerifyFailure>) {
    let mut w = TlvWriter::with_capacity(128);
    w.push_u8(u8::from(rep.passed));
    w.push_u32_str(&exp.stage);
    w.push_u8(u8::from(exp.contains.is_some()));
    if let Some(sub) = &exp.contains {
        w.push_u32_str(sub);
    }
    w.push_str_pairs(rep.failures.iter().map(|f| (&f.stage, &f.message)));
    let mut fails = Vec::new();
    let m = invoke_runner(
        "eval_expect_failure",
        None,
        &w.into_vec(),
        None,
        &[],
        "test",
        &mut fails,
    );
    (m.passed > 0 && fails.is_empty(), fails)
}
