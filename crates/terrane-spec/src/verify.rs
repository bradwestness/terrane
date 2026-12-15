//! Full-stack spec verifier: capabilities + signatures + Z3 contracts + Wasm/fuel/arena budgets + scenarios.

use crate::ast::{ExportSpec, Spec};
use crate::eval::subst_vars;
use crate::linker::resolve_and_link;
use crate::policy::{effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::scenarios::run_all_scenarios;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use terrane_ir::Module;
use terrane_smt::{ObligationStatus, Z3Config, prove_smt_bundle_subset};
use terrane_wasm::{
    check_module_caps_self_hosted, check_module_self_hosted, emit_wasm_with_exports,
    generate_vcs_for_module,
};

/// Configuration for running [`verify_module_against_spec`].
#[derive(Debug, Clone)]
pub struct VerifyConfig {
    /// Z3 solver configuration.
    pub z3: Z3Config,
    /// Deterministic seed used to sample `property(seeds: N)` ranges.
    pub property_seed: u64,
    /// `(specs_root, src_root)` search roots used to resolve `## Dependencies` plates.
    pub plate_search_roots: Vec<(PathBuf, PathBuf)>,
}

impl Default for VerifyConfig {
    fn default() -> Self {
        Self {
            z3: Z3Config::default(),
            property_seed: 0x7E44_A4E0_0000_0001,
            plate_search_roots: vec![(PathBuf::from("specs"), PathBuf::from("."))],
        }
    }
}

/// A single structured verification failure returned to agents or humans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyFailure {
    /// Verification stage (`check`, `capabilities`, `exports`, `proof`, `budget`, `scenario`).
    pub stage: String,
    /// Concise failure explanation.
    pub message: String,
    /// Optional counterexample or witness map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<BTreeMap<String, String>>,
}

/// Complete machine-readable report from verifying a Terrane module against a `.trn.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyReport {
    /// Spec name.
    pub spec: String,
    /// Module name.
    pub module: String,
    /// `true` iff every gate (check, capabilities, exports, Z3 proofs, budgets, scenarios) passed.
    pub passed: bool,
    /// Number of Z3 obligations proved.
    pub obligations_proved: usize,
    /// Total Z3 obligations checked.
    pub obligations_total: usize,
    /// Number of scenario & property executions passed.
    pub scenarios_passed: usize,
    /// Emitted `.wasm` size in bytes (when emission succeeded).
    pub wasm_bytes: Option<usize>,
    /// Peak Wasm instruction fuel observed across scenarios.
    pub peak_fuel: u64,
    /// Peak linear-memory arena bytes observed across scenarios.
    pub peak_arena_bytes: u32,
    /// Structured failures (empty when `passed == true`).
    pub failures: Vec<VerifyFailure>,
}

/// Verifies `module` against every boundary rule in `spec`.
#[must_use]
pub fn verify_module_against_spec(
    spec: &Spec,
    module: &Module,
    cfg: &VerifyConfig,
) -> VerifyReport {
    let mut failures = Vec::new();

    // 0. Resolve & tree-shake any declared `## Dependencies` plates with capability attenuation.
    let (effective_module, proof_targets) = if spec.deps.is_empty() {
        (module.clone(), None)
    } else {
        match resolve_and_link(spec, module, &cfg.plate_search_roots) {
            Ok(linked) => (linked.module, Some(linked.local_functions)),
            Err(dep_failures) => return failed_report(spec, module, dep_failures),
        }
    };

    // 1. Static type / ownership / effect check.
    let check_ok = run_static_check(&effective_module, &mut failures);

    // 2. Capability boundary gate.
    check_capabilities(spec, &effective_module, &mut failures);

    // 3. Export signatures & spec-authoritative contract overlay (prevents agent contract cheating).
    let Some(contracted_module) = overlay_spec_contracts(spec, &effective_module, &mut failures)
    else {
        return failed_report(spec, module, failures);
    };

    match check_module_self_hosted(&contracted_module) {
        Ok(spec_contract_check) if spec_contract_check.ok => {}
        Ok(spec_contract_check) => {
            for d in spec_contract_check.diagnostics {
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message: format!(
                        "spec contract error ({}:{}): {}",
                        d.span.line, d.span.col, d.message
                    ),
                    witness: None,
                });
            }
            return failed_report(spec, module, failures);
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("spec contract check failed: {e}"),
                witness: None,
            });
            return failed_report(spec, module, failures);
        }
    }

    // 4. Z3 SMT proof verification (modular over local functions when linked against verified plates).
    let (obligations_proved, obligations_total) = run_proof_gate(
        &contracted_module,
        proof_targets.as_ref(),
        &cfg.z3,
        &mut failures,
    );

    if !check_ok {
        return VerifyReport {
            spec: spec.name.clone(),
            module: module.name.clone(),
            passed: false,
            obligations_proved,
            obligations_total,
            scenarios_passed: 0,
            wasm_bytes: None,
            peak_fuel: 0,
            peak_arena_bytes: 0,
            failures,
        };
    }

    // 5. Wasm emission + binary size budget.
    let Some(wasm) = emit_and_check_wasm_budget(&effective_module, spec, &mut failures) else {
        return VerifyReport {
            spec: spec.name.clone(),
            module: module.name.clone(),
            passed: false,
            obligations_proved,
            obligations_total,
            scenarios_passed: 0,
            wasm_bytes: None,
            peak_fuel: 0,
            peak_arena_bytes: 0,
            failures,
        };
    };

    // 6. Deterministic scenarios, seeded properties & fuel/arena budgets.
    let fixture_roots: Vec<PathBuf> = cfg
        .plate_search_roots
        .iter()
        .map(|(_, src_root)| src_root.clone())
        .collect();
    let metrics = run_all_scenarios(
        spec,
        &effective_module,
        &wasm,
        cfg.property_seed,
        &fixture_roots,
        &mut failures,
    );

    VerifyReport {
        spec: spec.name.clone(),
        module: module.name.clone(),
        passed: failures.is_empty(),
        obligations_proved,
        obligations_total,
        scenarios_passed: metrics.passed,
        wasm_bytes: Some(wasm.len()),
        peak_fuel: metrics.peak_fuel,
        peak_arena_bytes: metrics.peak_arena_bytes,
        failures,
    }
}

fn emit_and_check_wasm_budget(
    effective_module: &Module,
    spec: &Spec,
    failures: &mut Vec<VerifyFailure>,
) -> Option<Vec<u8>> {
    let public_exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
    let wasm = match emit_wasm_with_exports(effective_module, Some(&public_exports)) {
        Ok(bytes) => bytes,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "wasm".to_owned(),
                message: e.to_string(),
                witness: None,
            });
            return None;
        }
    };
    if let Some(max_bytes) = spec.budget.max_wasm_bytes
        && wasm.len() > max_bytes
    {
        failures.push(VerifyFailure {
            stage: "budget".to_owned(),
            message: format!(
                "emitted Wasm size {} bytes exceeds budget max_wasm_bytes {max_bytes}",
                wasm.len()
            ),
            witness: None,
        });
    }
    Some(wasm)
}

fn run_static_check(module: &Module, failures: &mut Vec<VerifyFailure>) -> bool {
    match check_module_self_hosted(module) {
        Ok(check) => {
            if !check.ok {
                for d in check.diagnostics {
                    failures.push(VerifyFailure {
                        stage: "check".to_owned(),
                        message: format!(
                            "[{}] ({}:{}): {}",
                            d.code.code_str(),
                            d.span.line,
                            d.span.col,
                            d.message
                        ),
                        witness: None,
                    });
                }
            }
            check.ok
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "check".to_owned(),
                message: format!("self-hosted checker failed: {e}"),
                witness: None,
            });
            false
        }
    }
}

fn failed_report(spec: &Spec, module: &Module, failures: Vec<VerifyFailure>) -> VerifyReport {
    VerifyReport {
        spec: spec.name.clone(),
        module: module.name.clone(),
        passed: false,
        obligations_proved: 0,
        obligations_total: 0,
        scenarios_passed: 0,
        wasm_bytes: None,
        peak_fuel: 0,
        peak_arena_bytes: 0,
        failures,
    }
}

fn check_capabilities(spec: &Spec, module: &Module, failures: &mut Vec<VerifyFailure>) {
    for eff in &spec.capabilities.allow {
        if spec.capabilities.deny.contains(eff) {
            failures.push(VerifyFailure {
                stage: "capabilities".to_owned(),
                message: format!("spec conflict: capability '{eff}' is both allowed and denied"),
                witness: None,
            });
        }
    }

    let cap_flags = pack_cap_flags(&spec.capabilities);
    for func in &module.functions {
        let fn_mask = effects_to_mask(&func.effects);
        if fn_mask == 0 {
            continue;
        }
        match check_module_caps_self_hosted(cap_flags, fn_mask) {
            Ok(0) => {}
            Ok(bad_mask) => {
                for eff in mask_to_effects(bad_mask) {
                    let msg = if spec.capabilities.deny.contains(&eff) {
                        format!(
                            "function '{}' uses capability '{eff}' which is explicitly denied by spec",
                            func.name
                        )
                    } else {
                        format!(
                            "function '{}' uses capability '{eff}' which is outside spec allowlist",
                            func.name
                        )
                    };
                    failures.push(VerifyFailure {
                        stage: "capabilities".to_owned(),
                        message: msg,
                        witness: None,
                    });
                }
            }
            Err(e) => failures.push(VerifyFailure {
                stage: "capabilities".to_owned(),
                message: format!("self-hosted plate_linker.wasm cap check failed: {e}"),
                witness: None,
            }),
        }
    }
}

fn overlay_spec_contracts(
    spec: &Spec,
    module: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> Option<Module> {
    let mut cloned = module.clone();
    let mut missing_or_mismatched = false;
    let mut seen_exports = BTreeSet::new();

    for exp in &spec.exports {
        if !seen_exports.insert(exp.name.as_str()) {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("duplicate export specification for function '{}'", exp.name),
                witness: None,
            });
            missing_or_mismatched = true;
            continue;
        }
        let Some(func) = cloned.functions.iter_mut().find(|f| f.name == exp.name) else {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("missing required exported function '{}'", exp.name),
                witness: None,
            });
            missing_or_mismatched = true;
            continue;
        };
        if !matches_signature(exp, func, failures) {
            missing_or_mismatched = true;
            continue;
        }
        let mut renames = BTreeMap::new();
        for (sp, mp) in exp.params.iter().zip(func.params.iter()) {
            if sp.name != mp.name {
                renames.insert(sp.name.clone(), mp.name.clone());
            }
        }
        func.requires = exp
            .requires
            .iter()
            .map(|e| subst_vars(e, &renames))
            .collect();
        func.ensures = exp
            .ensures
            .iter()
            .map(|e| subst_vars(e, &renames))
            .collect();
    }

    if missing_or_mismatched {
        None
    } else {
        Some(cloned)
    }
}

fn matches_signature(
    exp: &ExportSpec,
    func: &terrane_ir::Function,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let mut ok = true;
    if func.params.len() != exp.params.len() {
        failures.push(VerifyFailure {
            stage: "exports".to_owned(),
            message: format!(
                "export '{}' expects {} param(s), implementation has {}",
                exp.name,
                exp.params.len(),
                func.params.len()
            ),
            witness: None,
        });
        return false;
    }
    for (idx, (sp, mp)) in exp.params.iter().zip(func.params.iter()).enumerate() {
        if sp.name == "result" {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!(
                    "export '{}' param #{idx} cannot use reserved name 'result'",
                    exp.name
                ),
                witness: None,
            });
            ok = false;
        }
        if mp.name == "result" {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!(
                    "export '{}' implementation param #{idx} cannot use reserved name 'result'",
                    exp.name
                ),
                witness: None,
            });
            ok = false;
        }
        if sp.ty != mp.ty {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!(
                    "export '{}' param #{idx} ('{}') expects type '{}', implementation has '{}'",
                    exp.name, sp.name, sp.ty, mp.ty
                ),
                witness: None,
            });
            ok = false;
        }
    }
    if func.ret != exp.ret {
        failures.push(VerifyFailure {
            stage: "exports".to_owned(),
            message: format!(
                "export '{}' expects return type '{}', implementation has '{}'",
                exp.name, exp.ret, func.ret
            ),
            witness: None,
        });
        ok = false;
    }
    ok
}

fn run_proof_gate(
    module: &Module,
    targets: Option<&BTreeSet<String>>,
    z3_cfg: &Z3Config,
    failures: &mut Vec<VerifyFailure>,
) -> (usize, usize) {
    let vcs = match generate_vcs_for_module(module) {
        Ok(out) => out,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "proof".to_owned(),
                message: e.to_string(),
                witness: None,
            });
            return (0, 0);
        }
    };
    let result = prove_smt_bundle_subset(&module.name, &vcs.smt_bundle, targets, z3_cfg);
    match result {
        Ok(report) => {
            for ob in report.obligations {
                if ob.status != ObligationStatus::Proved {
                    failures.push(VerifyFailure {
                        stage: "proof".to_owned(),
                        message: format!(
                            "{} ({}) failed: {}",
                            ob.function, ob.kind, ob.description
                        ),
                        witness: ob.counterexample,
                    });
                }
            }
            (report.proved, report.total)
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "proof".to_owned(),
                message: e.to_string(),
                witness: None,
            });
            (0, 0)
        }
    }
}
