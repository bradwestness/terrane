//! Full-stack spec verifier: capabilities + signatures + Z3 contracts + Wasm/fuel/arena budgets + scenarios.

use crate::ir::{Module, format_module};
use crate::smt::{ObligationStatus, Z3Config, prove_smt_bundle_subset};
use crate::spec::ast::Spec;
use crate::spec::budget_stress::run_extremal_budget_stress;
use crate::spec::linker::resolve_and_link;
use crate::spec::policy::{effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::spec::scenarios::run_all_scenarios;
use crate::spec::verify_contracts::{
    check_contracted_source, expand_spec_invariants, overlay_spec_contracts,
};
use crate::wasm::{
    SmtMode, check_module_caps_self_hosted, check_source_self_hosted, emit_wasm_with_exports,
    format_source_snippet, generate_vcs_for_source_mode,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Configuration for running [`verify_module_against_spec`].
#[derive(Debug, Clone)]
pub struct VerifyConfig {
    /// Z3 solver configuration.
    pub z3: Z3Config,
    /// Deterministic seed used to sample `property(seeds: N)` ranges.
    pub property_seed: u64,
    /// Search root directories used to resolve `## Dependencies` plates and `@file(...)` fixtures.
    pub plate_search_roots: Vec<PathBuf>,
    /// Optional SMT arithmetic proof mode override (`None` uses the spec's `- Overflow:` setting).
    pub smt_mode: Option<SmtMode>,
}

impl Default for VerifyConfig {
    fn default() -> Self {
        Self {
            z3: Z3Config::default(),
            property_seed: 0x7E44_A4E0_0000_0001,
            plate_search_roots: vec![PathBuf::from("plates")],
            smt_mode: None,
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
    /// Number of automatic extremal boundary budget stress probes passed.
    #[serde(default)]
    pub extremal_probes_passed: usize,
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
    let formatted_src = format_module(&effective_module);
    let check_ok = run_static_check(&formatted_src, &mut failures);

    // 2. Capability boundary gate.
    check_capabilities(spec, &effective_module, &mut failures);

    // Short-circuit before contract overlay & Z3 proofs when static checking fails,
    // avoiding slow and noisy secondary solver errors on ill-typed IR.
    if !check_ok {
        return failed_report(spec, module, failures);
    }

    // 3. Expand module-level `## Invariants` and overlay spec-authoritative contracts.
    let expanded_spec = match expand_spec_invariants(spec, &effective_module) {
        Ok(s) => s,
        Err(inv_failures) => {
            failures.extend(inv_failures);
            return failed_report(spec, module, failures);
        }
    };
    let Some(contracted_src) =
        overlay_spec_contracts(&expanded_spec, &formatted_src, &mut failures)
    else {
        return failed_report(spec, module, failures);
    };
    if contracted_src != formatted_src && !check_contracted_source(&contracted_src, &mut failures) {
        return failed_report(spec, module, failures);
    }

    // 4. Z3 SMT proof verification (modular over local functions when linked against verified plates).
    let effective_smt_mode = cfg
        .smt_mode
        .or(spec.budget.smt_mode)
        .unwrap_or(SmtMode::Int);
    let (obligations_proved, obligations_total) = run_proof_gate(
        &effective_module.name,
        &contracted_src,
        proof_targets.as_ref(),
        &cfg.z3,
        effective_smt_mode,
        &mut failures,
    );

    // 5. Wasm emission + binary size budget.
    let Some(wasm) = emit_and_check_wasm_budget(&effective_module, spec, &mut failures) else {
        return VerifyReport {
            spec: spec.name.clone(),
            module: module.name.clone(),
            passed: false,
            obligations_proved,
            obligations_total,
            scenarios_passed: 0,
            extremal_probes_passed: 0,
            wasm_bytes: None,
            peak_fuel: 0,
            peak_arena_bytes: 0,
            failures,
        };
    };

    // 6. Deterministic scenarios, seeded properties & extremal boundary budget stress.
    let metrics = run_all_scenarios(
        spec,
        &effective_module,
        &wasm,
        cfg.property_seed,
        &cfg.plate_search_roots,
        &mut failures,
    );
    let stress =
        run_extremal_budget_stress(&expanded_spec, &effective_module, &wasm, &mut failures);

    VerifyReport {
        spec: spec.name.clone(),
        module: module.name.clone(),
        passed: failures.is_empty(),
        obligations_proved,
        obligations_total,
        scenarios_passed: metrics.passed,
        extremal_probes_passed: stress.probes_passed,
        wasm_bytes: Some(wasm.len()),
        peak_fuel: metrics.peak_fuel.max(stress.peak_fuel),
        peak_arena_bytes: metrics.peak_arena_bytes.max(stress.peak_arena_bytes),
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

fn run_static_check(formatted_src: &str, failures: &mut Vec<VerifyFailure>) -> bool {
    match check_source_self_hosted(formatted_src) {
        Ok(check) => {
            if !check.ok {
                for d in check.diagnostics {
                    let mut message = format!(
                        "[{}] ({}:{}): {}",
                        d.code.code_str(),
                        d.span.line,
                        d.span.col,
                        d.message
                    );
                    if let Some(snippet) = d.snippet {
                        message.push('\n');
                        message.push_str(&snippet);
                    }
                    failures.push(VerifyFailure {
                        stage: "check".to_owned(),
                        message,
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
        extremal_probes_passed: 0,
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

fn run_proof_gate(
    module_name: &str,
    contracted_src: &str,
    targets: Option<&BTreeSet<String>>,
    z3_cfg: &Z3Config,
    smt_mode: SmtMode,
    failures: &mut Vec<VerifyFailure>,
) -> (usize, usize) {
    let vcs = match generate_vcs_for_source_mode(contracted_src, smt_mode) {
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
    let result = prove_smt_bundle_subset(module_name, &vcs.smt_bundle, targets, z3_cfg);
    match result {
        Ok(report) => {
            for ob in report.obligations {
                if ob.status != ObligationStatus::Proved {
                    let mut message =
                        format!("{} ({}) failed: {}", ob.function, ob.kind, ob.description);
                    if let Some(snippet) =
                        format_source_snippet(contracted_src, ob.span.line, ob.span.col)
                    {
                        message.push('\n');
                        message.push_str(&snippet);
                    }
                    failures.push(VerifyFailure {
                        stage: "proof".to_owned(),
                        message,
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
