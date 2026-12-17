//! Convention-over-configuration recursive directory verification for hierarchical Terrane spec
//! trees and `.trn` modules, backed by Terrane's self-hosted `cli.wasm::plan_workspace`
//! (`cli/workspace/planner`).

use crate::spec::ast::{Budget, CapabilityPolicy};
use crate::spec::bindings::collect_ancestor_bindings;
use crate::spec::parse_spec;
use crate::spec::plate_plan::unpack_policy_and_budget;
use crate::spec::policy::apply_complexity_chain;
use crate::spec::verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
use crate::wasm::tlv::TlvReader;
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, parse_module, run_wasm_args,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Verification result for a single spec discovered during recursive directory verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecCheckEntry {
    /// Path to the spec file.
    pub spec_path: String,
    /// Matched `.trn` implementation path (if resolved).
    pub module_path: Option<String>,
    /// Ancestor policy files enforced on this spec (outermost first).
    pub applied_policies: Vec<String>,
    /// Detailed verification report.
    pub report: VerifyReport,
}

/// Aggregated report from verifying an entire directory tree of specs against `.trn` modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryVerifyReport {
    /// Root specs directory walked.
    pub specs_dir: String,
    /// Root source directory searched for `.trn` modules.
    pub src_dir: String,
    /// `true` iff every discovered spec matched a module and passed all policy & verification gates.
    pub passed: bool,
    /// Total non-policy specs verified.
    pub specs_checked: usize,
    /// Total unique directory policy files loaded.
    pub policies_loaded: usize,
    /// Per-spec reports in deterministic sorted order.
    pub results: Vec<SpecCheckEntry>,
}

struct PlannedSpec {
    spec_rel: String,
    spec_name: String,
    module_rel: Option<String>,
    applied_policies: Vec<String>,
    failures: Vec<VerifyFailure>,
    capabilities: CapabilityPolicy,
    budget: Budget,
}

/// Recursively verifies all `.trn.v.md` files under `specs_dir` against matching
/// `.trn` modules under `src_dir`, automatically applying ancestor `_plate.trn.v.md` ceilings
/// via self-hosted `cli.wasm::plan_workspace`.
///
/// # Errors
/// Returns an error if either directory cannot be read, if no spec files are found under
/// `specs_dir`, or if any spec, policy, or `.trn` module fails to parse.
pub fn verify_directory(
    specs_dir: &Path,
    src_dir: &Path,
    cfg: &VerifyConfig,
) -> Result<DirectoryVerifyReport, String> {
    let _ = fs::read_dir(specs_dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", specs_dir.display()))?;
    let _ = fs::read_dir(src_dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", src_dir.display()))?;

    let (policies_loaded, plan) = plan_workspace_self_hosted(specs_dir, src_dir)?;
    let policy_budgets = load_policy_budgets(specs_dir, &plan);
    let results = verify_planned_parallel(specs_dir, src_dir, &plan, &policy_budgets, cfg)?;
    let passed = results.iter().all(|r| r.report.passed);

    Ok(DirectoryVerifyReport {
        specs_dir: specs_dir.display().to_string(),
        src_dir: src_dir.display().to_string(),
        passed,
        specs_checked: results.len(),
        policies_loaded,
        results,
    })
}

fn plan_workspace_self_hosted(
    specs_dir: &Path,
    src_dir: &Path,
) -> Result<(usize, Vec<PlannedSpec>), String> {
    let specs_label = specs_dir.display().to_string();
    let src_label = src_dir.display().to_string();
    let mut mounts = BTreeMap::new();
    mounts.insert("specs".to_owned(), specs_dir.to_path_buf());
    mounts.insert("src".to_owned(), src_dir.to_path_buf());
    let run_cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        fs_host_mounts: mounts,
        fs_read_only: true,
        fs_max_file_bytes: 4 * 1024 * 1024,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "plan_workspace",
        &[
            WasmArg::Bytes(specs_label.as_bytes()),
            WasmArg::Bytes(src_label.as_bytes()),
        ],
        OutputKind::Bytes,
        &run_cfg,
    )
    .map_err(|e| format!("self-hosted cli.wasm::plan_workspace failed: {e}"))?
    .output_bytes
    .ok_or_else(|| "cli.wasm::plan_workspace returned no bytes".to_owned())?;

    decode_workspace_plan(&raw)
}

fn decode_workspace_plan(raw: &[u8]) -> Result<(usize, Vec<PlannedSpec>), String> {
    let Some((&status, rest)) = raw.split_first() else {
        return Err("cli.wasm::plan_workspace returned empty output".to_owned());
    };
    if status != 0 {
        return Err(String::from_utf8_lossy(rest).into_owned());
    }
    let mut r = TlvReader::new(rest, "plan_workspace");
    let map_e = |e| format!("cli.wasm::plan_workspace malformed TLV: {e}");
    let policies_loaded = r.read_u32().map_err(map_e)?;
    let count = r.read_u32().map_err(map_e)?;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let spec_rel = r.read_str().map_err(map_e)?;
        let spec_name = r.read_str().map_err(map_e)?;
        let has_mod = r.read_u8().map_err(map_e)? != 0;
        let mod_str = r.read_str().map_err(map_e)?;
        let applied_policies = r.read_str_list().map_err(map_e)?;
        let fail_cnt = r.read_u32().map_err(map_e)?;
        let mut failures = Vec::with_capacity(fail_cnt);
        for _ in 0..fail_cnt {
            failures.push(VerifyFailure {
                stage: r.read_str().map_err(map_e)?,
                message: r.read_str().map_err(map_e)?,
                witness: None,
            });
        }
        let (capabilities, budget) = unpack_policy_and_budget(
            r.read_i64().map_err(map_e)?,
            r.read_i64().map_err(map_e)?,
            r.read_i64().map_err(map_e)?,
            r.read_i64().map_err(map_e)?,
        );
        entries.push(PlannedSpec {
            spec_rel,
            spec_name,
            module_rel: has_mod.then_some(mod_str),
            applied_policies,
            failures,
            capabilities,
            budget,
        });
    }
    r.expect_eof().map_err(map_e)?;
    Ok((policies_loaded, entries))
}

fn load_policy_budgets(specs_dir: &Path, plan: &[PlannedSpec]) -> BTreeMap<String, Budget> {
    let mut budgets = BTreeMap::new();
    for entry in plan {
        for rel in &entry.applied_policies {
            if budgets.contains_key(rel) {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(specs_dir.join(rel))
                && let Ok(spec) = parse_spec(&raw)
            {
                budgets.insert(rel.clone(), spec.budget);
            }
        }
    }
    budgets
}

fn verify_planned_parallel(
    specs_dir: &Path,
    src_dir: &Path,
    plan: &[PlannedSpec],
    policy_budgets: &BTreeMap<String, Budget>,
    cfg: &VerifyConfig,
) -> Result<Vec<SpecCheckEntry>, String> {
    if plan.len() <= 1 {
        return plan
            .iter()
            .map(|p| verify_one_planned(specs_dir, src_dir, p, policy_budgets, cfg))
            .collect();
    }

    let worker_count = std::thread::available_parallelism()
        .map_or(4, std::num::NonZeroUsize::get)
        .clamp(1, 8)
        .min(plan.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: std::sync::Mutex<Vec<Option<Result<SpecCheckEntry, String>>>> =
        std::sync::Mutex::new((0..plan.len()).map(|_| None).collect());

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let next_ref = &next;
            let slots_ref = &slots;
            scope.spawn(move || {
                loop {
                    let idx = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= plan.len() {
                        break;
                    }
                    let res =
                        verify_one_planned(specs_dir, src_dir, &plan[idx], policy_budgets, cfg);
                    let mut guard = slots_ref
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    guard[idx] = Some(res);
                }
            });
        }
    });

    let finished = slots
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut results = Vec::with_capacity(plan.len());
    for slot in finished {
        results.push(slot.ok_or_else(|| "parallel spec worker exited early".to_owned())??);
    }
    Ok(results)
}

fn verify_one_planned(
    specs_dir: &Path,
    src_dir: &Path,
    planned: &PlannedSpec,
    policy_budgets: &BTreeMap<String, Budget>,
    cfg: &VerifyConfig,
) -> Result<SpecCheckEntry, String> {
    let spec_path = specs_dir.join(&planned.spec_rel);
    let applied_policies: Vec<String> = planned
        .applied_policies
        .iter()
        .map(|rel| specs_dir.join(rel).display().to_string())
        .collect();

    let Some(mod_rel) = &planned.module_rel else {
        return Ok(missing_module_entry(&spec_path, planned, applied_policies));
    };

    let spec_src = fs::read_to_string(&spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut effective_spec = parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse spec '{}': {e}", spec_path.display()))?;
    if effective_spec.is_interface {
        return Ok(forbidden_interface_impl_entry(
            &spec_path,
            &src_dir.join(mod_rel),
            &effective_spec.name,
            planned,
            applied_policies,
        ));
    }
    effective_spec.capabilities = planned.capabilities.clone();
    let mut effective_budget = planned.budget.clone();
    effective_budget.max_fn_params = effective_spec.budget.max_fn_params;
    effective_budget.max_fn_branches = effective_spec.budget.max_fn_branches;
    effective_budget.max_loop_depth = effective_spec.budget.max_loop_depth;
    effective_budget.max_fn_lines = effective_spec.budget.max_fn_lines;
    effective_budget.max_file_lines = effective_spec.budget.max_file_lines;
    let anc_budgets: Vec<(String, Budget)> = planned
        .applied_policies
        .iter()
        .filter_map(|rel| {
            policy_budgets
                .get(rel)
                .map(|b| (specs_dir.join(rel).display().to_string(), b.clone()))
        })
        .collect();
    let complexity_viols = apply_complexity_chain(&anc_budgets, &mut effective_budget);
    effective_spec.budget = effective_budget;
    collect_ancestor_bindings(&spec_path, &mut effective_spec.bindings);

    let module_path = src_dir.join(mod_rel);
    let mod_src = crate::spec::read_module_source(&module_path)?;
    let module = parse_module(&mod_src)
        .map_err(|e| format!("failed to parse '{}': {e}", module_path.display()))?;

    let mut effective_cfg = cfg.clone();
    effective_cfg.local_source_path = Some(module_path.clone());
    if !effective_spec.deps.is_empty() {
        let mut anc = spec_path.parent();
        while let Some(dir) = anc {
            if !dir.as_os_str().is_empty()
                && !effective_cfg.plate_search_roots.iter().any(|p| p == dir)
            {
                effective_cfg.plate_search_roots.push(dir.to_path_buf());
            }
            if dir.file_name().and_then(|n| n.to_str()) == Some("plates") {
                break;
            }
            anc = dir.parent();
        }
    }

    let mut report = verify_module_against_spec(&effective_spec, &module, &effective_cfg);
    if !planned.failures.is_empty() || !complexity_viols.is_empty() {
        let mut combined = planned.failures.clone();
        combined.extend(complexity_viols);
        combined.extend(report.failures);
        report.failures = combined;
        report.passed = false;
    }

    Ok(SpecCheckEntry {
        spec_path: spec_path.display().to_string(),
        module_path: Some(module_path.display().to_string()),
        applied_policies,
        report,
    })
}

fn missing_module_entry(
    spec_path: &Path,
    planned: &PlannedSpec,
    applied_policies: Vec<String>,
) -> SpecCheckEntry {
    let is_iface = fs::read_to_string(spec_path)
        .ok()
        .and_then(|s| parse_spec(&s).ok())
        .is_some_and(|sp| sp.is_interface);
    let passed = is_iface && planned.failures.is_empty();
    SpecCheckEntry {
        spec_path: spec_path.display().to_string(),
        module_path: None,
        applied_policies,
        report: VerifyReport::empty(
            planned.spec_name.clone(),
            if is_iface { "<interface>" } else { "<missing>" }.to_owned(),
            passed,
            planned.failures.clone(),
        ),
    }
}

fn forbidden_interface_impl_entry(
    spec_path: &Path,
    mod_path: &Path,
    spec_name: &str,
    planned: &PlannedSpec,
    applied_policies: Vec<String>,
) -> SpecCheckEntry {
    let mut failures = planned.failures.clone();
    if !failures.iter().any(|f| f.stage == "interface") {
        failures.push(VerifyFailure {
            stage: "interface".to_owned(),
            message: format!(
                "interface spec '{spec_name}' must not have a companion .trn implementation"
            ),
            witness: None,
        });
    }
    SpecCheckEntry {
        spec_path: spec_path.display().to_string(),
        module_path: Some(mod_path.display().to_string()),
        applied_policies,
        report: VerifyReport::empty(
            spec_name.to_owned(),
            "<interface>".to_owned(),
            false,
            failures,
        ),
    }
}
