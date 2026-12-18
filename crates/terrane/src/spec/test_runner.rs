//! Native Terrane Plate test runner (`<plate>/tests/*.trn.v.md` & `## Tests`) and Wasmtime host
//! bridge over self-hosted scenario, budget-stress, and `## Expect Failure` runners in `cli.wasm`.

use crate::ir::{Module, Type};
use crate::spec::parse_spec;
use crate::spec::plate::{PLATE_FILENAME, resolve_spec_module_path};
use crate::spec::policy::{
    apply_policy_ceiling, collect_ancestor_bindings, decode_verify_failures, effects_to_mask,
    pack_cap_flags,
};
use crate::spec::verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
use crate::spec::{Budget, ExpectFailure, Spec};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, WasmArg, call_cli_framed, parse_module};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SCENARIO_CLI_FUEL: u64 = 10_000_000_000;
const CLI_SCENARIO_CAP_MASK: u16 = 2047;

/// Structured result of running a single Terrane test specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSpecReport {
    /// Display path of the test `.trn.v.md` file.
    pub spec_path: String,
    /// Spec/module namespace declared in the `# <name>` heading.
    pub spec: String,
    /// `true` iff the test spec satisfied its positive or `## Expect Failure` contract.
    pub passed: bool,
    /// `true` when this spec asserts an expected verification failure (`## Expect Failure`).
    pub expected_failure: bool,
    /// Number of Z3 proof obligations discharged.
    pub obligations_proved: usize,
    /// Total Z3 proof obligations generated.
    pub obligations_total: usize,
    /// Number of test scenarios / assertions passed.
    pub scenarios_passed: usize,
    /// Peak Wasm instruction fuel observed across test scenarios.
    pub peak_fuel: u64,
    /// Peak linear-memory arena bytes observed across test scenarios.
    pub peak_arena_bytes: u32,
    /// Structured failures (empty when `passed == true`).
    pub failures: Vec<VerifyFailure>,
}

/// Aggregated report returned by [`run_test_suite`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSuiteReport {
    /// `true` iff every executed test spec passed (and at least one matched).
    pub passed: bool,
    /// Number of test specs executed.
    pub specs_run: usize,
    /// Number of test specs that passed.
    pub specs_passed: usize,
    /// Total individual test scenarios/assertions passed across all specs.
    pub tests_passed: usize,
    /// Per-spec reports in deterministic path order.
    pub results: Vec<TestSpecReport>,
}

/// Discovers all `**/tests/*.trn.v.md` test specs under `root` via `cli.wasm::discover_test_specs`.
pub fn discover_test_specs(root: &Path) -> Result<Vec<PathBuf>> {
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let _ = fs::read_dir(root)
        .with_context(|| format!("failed to read directory '{}'", root.display()))?;
    let cfg = RunConfig::with_fs_root(root.to_path_buf(), true, 500_000_000);
    let rest = call_cli_framed("discover_test_specs", &[], &cfg).map_err(anyhow::Error::msg)?;
    Ok(TlvReader::new(&rest, "discover_test_specs")
        .read_str_list()?
        .into_iter()
        .map(|rel| root.join(rel))
        .collect())
}

pub(crate) fn infer_plate_search_roots(spec_path: &Path, extra_roots: &[PathBuf]) -> Vec<PathBuf> {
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

/// Runs a single Terrane test specification against its companion `.trn` implementation.
pub fn run_test_spec(spec_path: &Path, cfg: &VerifyConfig) -> Result<TestSpecReport> {
    let read_spec = |p: &Path| -> Result<Spec> {
        let raw =
            fs::read_to_string(p).with_context(|| format!("failed to read '{}'", p.display()))?;
        parse_spec(&raw).with_context(|| format!("failed to parse '{}'", p.display()))
    };
    let mut spec = read_spec(spec_path)?;
    let mut pol_failures = Vec::new();
    if let Some(local_plate) = spec_path
        .parent()
        .map(|d| d.join(PLATE_FILENAME))
        .filter(|p| p.is_file())
    {
        let pol = read_spec(&local_plate)?;
        (spec, pol_failures) =
            apply_policy_ceiling(&pol, &local_plate.display().to_string(), &spec);
    }
    let had_pol_fail = !pol_failures.is_empty();
    let report = if had_pol_fail {
        VerifyReport::empty(spec.name.clone(), spec.name.clone(), false, pol_failures)
    } else {
        if spec.expect_failure.is_none() {
            spec.auto_test_exports = spec
                .exports
                .iter()
                .filter(|e| e.params.is_empty() && e.ret == Type::Bool)
                .map(|e| e.name.clone())
                .collect();
        }
        collect_ancestor_bindings(spec_path, &mut spec.bindings);
        let mod_path = resolve_spec_module_path(spec_path);
        let module =
            parse_module(&crate::spec::read_module_source(&mod_path).map_err(anyhow::Error::msg)?)
                .with_context(|| format!("failed to parse test module '{}'", mod_path.display()))?;
        let mut ecfg = cfg.clone();
        ecfg.local_source_path = Some(mod_path);
        ecfg.plate_search_roots = infer_plate_search_roots(spec_path, &cfg.plate_search_roots);
        if let Some(dir) = spec_path.parent()
            && !ecfg.plate_search_roots.iter().any(|r| r == dir)
        {
            ecfg.plate_search_roots.push(dir.to_path_buf());
        }
        verify_module_against_spec(&spec, &module, &ecfg)
    };
    let (passed, expected_failure, scenarios_passed, failures) = match &spec.expect_failure {
        Some(exp) if !had_pol_fail => {
            let (matched, fails) = eval_expect_failure(exp, &report);
            (matched, true, usize::from(matched), fails)
        }
        Some(_) => (false, true, 0, report.failures),
        None => (
            report.passed,
            false,
            report.scenarios_passed,
            report.failures,
        ),
    };
    Ok(TestSpecReport {
        spec_path: spec_path.display().to_string(),
        spec: spec.name,
        passed,
        expected_failure,
        obligations_proved: report.obligations_proved,
        obligations_total: report.obligations_total,
        scenarios_passed,
        peak_fuel: report.peak_fuel,
        peak_arena_bytes: report.peak_arena_bytes,
        failures,
    })
}

/// Discovers and executes all Terrane test specifications under `root`.
pub fn run_test_suite(
    root: &Path,
    filter: Option<&str>,
    cfg: &VerifyConfig,
) -> Result<TestSuiteReport> {
    let filter_lc = filter.map(str::to_ascii_lowercase);
    let (mut results, mut specs_passed, mut tests_passed) = (Vec::new(), 0, 0);
    for path in discover_test_specs(root)? {
        if let Some(f) = &filter_lc {
            let matched = path.display().to_string().to_ascii_lowercase().contains(f)
                || fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.lines().next().map(str::to_ascii_lowercase))
                    .is_some_and(|h| h.contains(f));
            if !matched {
                continue;
            }
        }
        let rep = run_test_spec(&path, cfg)?;
        if rep.passed {
            specs_passed += 1;
            tests_passed += rep.scenarios_passed;
        }
        results.push(rep);
    }
    let specs_run = results.len();
    Ok(TestSuiteReport {
        passed: specs_run > 0 && specs_passed == specs_run,
        specs_run,
        specs_passed,
        tests_passed,
        results,
    })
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
    let fs_host_mounts: BTreeMap<String, PathBuf> = fixture_roots
        .iter()
        .take(64)
        .enumerate()
        .map(|(i, r)| (format!("fix{i}"), r.clone()))
        .collect();
    let cfg = RunConfig {
        fuel_limit: SCENARIO_CLI_FUEL,
        allowed_effects_mask: Some(CLI_SCENARIO_CAP_MASK),
        wasm_exec_typed_module: module.map(|m| Arc::new(m.clone())),
        fs_host_mounts,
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
    match r.read_u8() {
        Ok(0) => {}
        tag => {
            let msg = if tag.is_ok() {
                r.read_str()
                    .unwrap_or_else(|_| "unknown runner error".to_owned())
            } else {
                "empty envelope".to_owned()
            };
            failures.push(VerifyFailure::new(stage, format!("{fn_name}: {msg}")));
            return ScenarioMetrics::default();
        }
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

fn push_budget_hdr(w: &mut TlvWriter, budget: &Budget) {
    let exec_fuel = budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    w.push_u64(exec_fuel);
    w.push_i64(
        budget
            .max_fuel
            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
    );
    w.push_i64(budget.max_arena_bytes.map_or(-1, i64::from));
}

fn encode_full_module_meta(module: &Module) -> Vec<u8> {
    let src = crate::ir::format_module(module);
    crate::wasm::call_cli_bytes(
        "encode_scenario_module_meta",
        &[WasmArg::Bytes(src.as_bytes())],
        500_000_000,
    )
    .unwrap_or_else(|_| vec![0u8; 8])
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
    let mut w = TlvWriter::with_capacity(512 + sc_tlv.len());
    push_budget_hdr(&mut w, &spec.budget);
    w.push_u64(property_seed);
    w.push_i64(pack_cap_flags(&spec.capabilities));
    w.push_u32_str(&spec.name);
    w.push_u32_bytes(&deps_w.into_vec());
    w.push_u32_bytes(&encode_full_module_meta(module));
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

fn eval_expect_failure(exp: &ExpectFailure, rep: &VerifyReport) -> (bool, Vec<VerifyFailure>) {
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
