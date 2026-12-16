//! Full-stack spec verifier: capabilities + signatures + Z3 contracts + Wasm/fuel/arena budgets + scenarios.
//!
//! Stages 1, 3, 4, and 5 (static check, invariant expansion, contract overlay, Z3 proof gate,
//! and export-filtered Wasm emission) execute in a single self-hosted `cli.wasm::run_compile_verify`
//! invocation, leaving Stage-0 Rust with only capability checks and typed scenario/fuzz execution.

use crate::ir::{Module, format_module};
use crate::smt::{ObligationStatus, ProofReport, Z3Config};
use crate::spec::ast::Spec;
use crate::spec::budget_stress::run_extremal_budget_stress;
use crate::spec::http_wire::validate_routes;
use crate::spec::linker::resolve_and_link_with_z3;
use crate::spec::policy::{effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::spec::scenarios::run_all_scenarios;
use crate::spec::verify_contracts::{
    encode_exports_tlv, encode_invariants_tlv, hydrate_expanded_requires,
};
use crate::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, SelfHostCheckOutput, SmtMode,
    check_module_caps_self_hosted, format_source_snippet, run_compile_verify_self_hosted,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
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
        let mut plate_search_roots = vec![PathBuf::from("plates")];
        let oci_root = crate::spec::oci::default_oci_plates_root();
        if oci_root.is_dir() {
            plate_search_roots.push(oci_root);
        }
        Self {
            z3: Z3Config::default(),
            property_seed: 0x7E44_A4E0_0000_0001,
            plate_search_roots,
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

/// Complete machine-readable report from verifying a Terrane module against a `.trn.v.md`.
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
    // 0. Resolve & tree-shake any declared `## Dependencies` plates (and verify `## Bindings`).
    let (effective_module, proof_targets, inherited_invariants) =
        match prepare_effective_module(spec, module, &cfg.plate_search_roots, &cfg.z3) {
            Ok(prepared) => prepared,
            Err(dep_failures) => return failed_report(spec, module, dep_failures),
        };

    let mut cap_failures = Vec::new();
    check_capabilities(spec, &effective_module, &mut cap_failures);
    if !spec.routes.is_empty() {
        validate_routes(spec, &mut cap_failures);
    }

    // 1–5. Single self-hosted `cli.wasm::run_compile_verify` pass:
    //      static check + invariant expansion + contract overlay + Z3 proof + Wasm emission.
    let formatted_src = format_module(&effective_module);
    let invs_tlv = (!spec.invariants.is_empty() || !inherited_invariants.is_empty())
        .then(|| encode_invariants_tlv(spec, &inherited_invariants));
    let exports_tlv = encode_exports_tlv(spec);
    let public_exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
    let effective_smt_mode = cfg
        .smt_mode
        .or(spec.budget.smt_mode)
        .unwrap_or(SmtMode::Int);

    let driver_req = CompileVerifyRequest {
        module_name: &effective_module.name,
        mod_src: &formatted_src,
        do_overlay: true,
        do_prove: true,
        do_emit: true,
        invs_tlv: invs_tlv.as_deref(),
        exports_tlv: Some(&exports_tlv),
        filter_exports: Some(&public_exports),
        smt_mode: effective_smt_mode,
        proof_targets: proof_targets.as_ref(),
        z3: Some(&cfg.z3),
    };

    let mut failures = Vec::new();
    let compiled = match run_compile_verify_self_hosted(&driver_req) {
        Ok(out) => out,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "check".to_owned(),
                message: format!("self-hosted cli.wasm verification driver failed: {e}"),
                witness: None,
            });
            failures.extend(cap_failures);
            return failed_report(spec, module, failures);
        }
    };

    if !apply_driver_outcome(
        &compiled.outcome,
        &compiled.check,
        cap_failures,
        &mut failures,
    ) {
        return failed_report(spec, module, failures);
    }

    let expanded_spec = match compiled.expanded_exports_tlv.as_deref() {
        Some(tlv) => Cow::Owned(hydrate_expanded_requires(spec, tlv)),
        None => Cow::Borrowed(spec),
    };
    let proof_src = compiled.contracted_src.as_deref().unwrap_or(&formatted_src);
    let (obligations_proved, obligations_total) =
        collect_proof_failures(compiled.smt_report, proof_src, &mut failures);

    let wasm = compiled.wasm_bytes;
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

type PreparedModule = (Module, Option<BTreeSet<String>>, Vec<(String, String)>);

fn prepare_effective_module(
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
    z3: &Z3Config,
) -> Result<PreparedModule, Vec<VerifyFailure>> {
    if spec.deps.is_empty() && spec.bindings.is_empty() {
        return Ok((module.clone(), None, Vec::new()));
    }
    let linked = resolve_and_link_with_z3(spec, module, search_roots, z3)?;
    Ok((
        linked.module,
        Some(linked.local_functions),
        linked.inherited_invariants,
    ))
}

fn apply_driver_outcome(
    outcome: &CompileVerifyOutcome,
    check: &SelfHostCheckOutput,
    cap_failures: Vec<VerifyFailure>,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match outcome {
        CompileVerifyOutcome::CheckFailed => {
            push_check_failures(check, "check", None, failures);
            failures.extend(cap_failures);
            false
        }
        CompileVerifyOutcome::OverlayFailed(msgs) => {
            failures.extend(cap_failures);
            for message in msgs {
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message: message.clone(),
                    witness: None,
                });
            }
            false
        }
        CompileVerifyOutcome::ContractCheckFailed(c_check) => {
            failures.extend(cap_failures);
            push_check_failures(c_check, "exports", Some("spec contract error"), failures);
            false
        }
        CompileVerifyOutcome::Ok => {
            failures.extend(cap_failures);
            true
        }
    }
}

fn push_check_failures(
    check: &SelfHostCheckOutput,
    stage: &str,
    prefix: Option<&str>,
    failures: &mut Vec<VerifyFailure>,
) {
    for d in &check.diagnostics {
        let mut message = match prefix {
            Some(p) => format!("{p} ({}:{}): {}", d.span.line, d.span.col, d.message),
            None => format!(
                "[{}] ({}:{}): {}",
                d.code.code_str(),
                d.span.line,
                d.span.col,
                d.message
            ),
        };
        if let Some(snippet) = &d.snippet {
            message.push('\n');
            message.push_str(snippet);
        }
        failures.push(VerifyFailure {
            stage: stage.to_owned(),
            message,
            witness: None,
        });
    }
}

fn collect_proof_failures(
    smt_report: Option<Result<ProofReport, String>>,
    proof_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> (usize, usize) {
    let Some(res) = smt_report else {
        failures.push(VerifyFailure {
            stage: "proof".to_owned(),
            message: "self-hosted verification driver returned no SMT report".to_owned(),
            witness: None,
        });
        return (0, 0);
    };
    match res {
        Ok(report) => {
            for ob in report.obligations {
                if ob.status != ObligationStatus::Proved {
                    let mut message =
                        format!("{} ({}) failed: {}", ob.function, ob.kind, ob.description);
                    if let Some(snippet) =
                        format_source_snippet(proof_src, ob.span.line, ob.span.col)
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
        Err(msg) => {
            failures.push(VerifyFailure {
                stage: "proof".to_owned(),
                message: msg,
                witness: None,
            });
            (0, 0)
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
