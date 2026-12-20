//! Full-stack spec verifier: capabilities + signatures + Z3 contracts + Wasm/fuel/arena budgets + scenarios.
//!
//! Stages 1, 3, 4, and 5 (static check, invariant expansion, contract overlay, Z3 proof gate,
//! and export-filtered Wasm emission) execute in a single self-hosted `cli.wasm::run_compile_verify`
//! invocation, leaving Stage-0 Rust with only capability checks and typed scenario/fuzz execution.

use crate::ir::{Module, format_module};
use crate::smt::{ObligationStatus, ProofReport, ProofTelemetry, Z3Config};
use crate::spec::Spec;
use crate::spec::http_server::validate_routes;
use crate::spec::linker::resolve_and_link_with_z3;
use crate::spec::plate::dir_trn_files;
use crate::spec::policy::{budget_complexity_limits, check_module_capabilities_wasm};
pub use crate::spec::test_runner::VerifyEvidenceMeta;
use crate::spec::test_runner::{
    build_evidence_meta, run_all_scenarios, run_extremal_budget_stress,
};
use crate::wasm::tlv::TlvWriter;
use crate::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, SelfHostCheckOutput, SmtMode, WasmArg,
    call_cli_bytes, check_complexity_self_hosted, run_compile_verify_self_hosted,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
    /// Optional path to the unlinked local `.trn` file or `.trn/<module>/` directory for raw-line complexity checks.
    pub local_source_path: Option<PathBuf>,
    /// Optional path to the `.trn.v.md` spec file (used to resolve relative `## Imports`).
    pub spec_path: Option<PathBuf>,
    /// Optional path to an `--attestations` JSON bundle for `## Imports` verification.
    pub attestations_path: Option<PathBuf>,
}
impl VerifyConfig {
    /// Creates a default [`VerifyConfig`] using the given Z3 solver binary path.
    #[must_use]
    pub fn with_z3(binary: String) -> Self {
        let mut cfg = Self::default();
        cfg.z3.binary = binary;
        cfg
    }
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
            local_source_path: None,
            spec_path: None,
            attestations_path: None,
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
impl VerifyFailure {
    /// Creates a structured verification failure without a counterexample witness.
    pub fn new(stage: &str, message: impl Into<String>) -> Self {
        Self {
            stage: stage.to_owned(),
            message: message.into(),
            witness: None,
        }
    }
}
/// Complete machine-readable report from verifying a Terrane module against a `.trn.v.md`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Optional per-function Z3 proof and VC-generator telemetry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof_telemetry: Option<ProofTelemetry>,
    /// Structured failures (empty when `passed == true`).
    pub failures: Vec<VerifyFailure>,
    /// Core 0.3 federation evidence metadata (omitted from legacy report serialization).
    #[serde(skip)]
    pub evidence: Option<VerifyEvidenceMeta>,
}
impl VerifyReport {
    /// Creates an empty report (no proofs, scenarios, or Wasm) with the given failures.
    #[must_use]
    pub fn empty(spec: String, module: String, passed: bool, failures: Vec<VerifyFailure>) -> Self {
        Self {
            spec,
            module,
            passed,
            failures,
            ..Self::default()
        }
    }
}
/// Verifies `module` against every boundary rule in `spec`.
#[must_use]
pub fn verify_module_against_spec(
    spec: &Spec,
    module: &Module,
    cfg: &VerifyConfig,
) -> VerifyReport {
    let mut rep = verify_module_raw(spec, module, cfg);
    if let Some(exp) = &spec.expect_failure {
        (rep.passed, rep.failures) = crate::spec::test_runner::eval_expect_failure(exp, &rep);
    }
    rep.evidence = Some(build_evidence_meta(spec, cfg, rep.passed));
    rep
}
fn verify_module_raw(spec: &Spec, module: &Module, cfg: &VerifyConfig) -> VerifyReport {
    let mut cap_failures = Vec::new();
    check_local_complexity(spec, module, cfg, &mut cap_failures);
    let fail = |f| VerifyReport::empty(spec.name.clone(), module.name.clone(), false, f);
    let (mut effective_module, proof_targets, inherited_invariants) =
        match prepare_effective_module(spec, module, cfg) {
            Ok(p) => p,
            Err(mut d) => {
                cap_failures.append(&mut d);
                return fail(cap_failures);
            }
        };
    let (invs_tlv, public_exports) = prepare_caps_and_overlays(
        spec,
        &effective_module,
        &inherited_invariants,
        &mut cap_failures,
    );
    let formatted_src = format_module(&effective_module);
    let driver_req = CompileVerifyRequest {
        do_overlay: true,
        do_prove: true,
        do_emit: true,
        invs_tlv: invs_tlv.as_deref(),
        exports_tlv: Some(&spec.exports_overlay_tlv),
        consts_tlv: (!spec.constants_tlv.is_empty()).then_some(spec.constants_tlv.as_slice()),
        filter_exports: Some(&public_exports),
        smt_mode: cfg
            .smt_mode
            .or(spec.budget.smt_mode)
            .unwrap_or(SmtMode::Int),
        proof_targets: proof_targets.as_ref(),
        z3: Some(&cfg.z3),
        ..CompileVerifyRequest::new(&effective_module.name, &formatted_src)
    };
    let mut failures = Vec::new();
    let compiled = match run_compile_verify_self_hosted(&driver_req) {
        Ok(out) => out,
        Err(e) => {
            failures.push(VerifyFailure::new(
                "check",
                format!("cli.wasm verification driver failed: {e}"),
            ));
            failures.extend(cap_failures);
            return fail(failures);
        }
    };
    if !apply_driver_outcome(
        &compiled.outcome,
        &compiled.check,
        cap_failures,
        &mut failures,
    ) {
        return fail(failures);
    }
    let stress_exports = compiled
        .expanded_exports_tlv
        .as_deref()
        .unwrap_or(&spec.exports_overlay_tlv);
    let proof_src = compiled.contracted_src.as_deref().unwrap_or(&formatted_src);
    let (obligations_proved, obligations_total, proof_telemetry) =
        collect_proof_failures(compiled.smt_report, proof_src, &mut failures);
    let wasm = compiled.wasm_bytes;
    check_wasm_budget_and_mark_reqs(spec, &mut effective_module, wasm.len(), &mut failures);
    let metrics = run_all_scenarios(
        spec,
        &effective_module,
        &wasm,
        cfg.property_seed,
        &cfg.plate_search_roots,
        &mut failures,
    );
    let stress = run_extremal_budget_stress(
        &spec.budget,
        stress_exports,
        &effective_module,
        &wasm,
        &mut failures,
    );
    VerifyReport {
        spec: spec.name.clone(),
        module: module.name.clone(),
        passed: failures.is_empty(),
        obligations_proved,
        obligations_total,
        scenarios_passed: metrics.passed,
        extremal_probes_passed: stress.passed,
        wasm_bytes: Some(wasm.len()),
        peak_fuel: metrics.peak_fuel.max(stress.peak_fuel),
        peak_arena_bytes: metrics.peak_arena_bytes.max(stress.peak_arena_bytes),
        proof_telemetry,
        failures,
        evidence: None,
    }
}
fn check_wasm_budget_and_mark_reqs(
    spec: &Spec,
    effective: &mut Module,
    wasm_len: usize,
    failures: &mut Vec<VerifyFailure>,
) {
    if let Some(max) = spec.budget.max_wasm_bytes.filter(|&m| wasm_len > m) {
        failures.push(VerifyFailure::new(
            "budget",
            format!("emitted Wasm size {wasm_len} bytes exceeds budget max_wasm_bytes {max}"),
        ));
    }
    for e in spec.exports.iter().filter(|e| !e.requires.is_empty()) {
        if let Some(f) = effective.functions.iter_mut().find(|f| f.name == e.name)
            && !f.canonical_src.contains("(req ")
        {
            f.canonical_src.push_str(" (req )");
        }
    }
}
fn prepare_caps_and_overlays(
    spec: &Spec,
    module: &Module,
    inherited: &[(String, String)],
    failures: &mut Vec<VerifyFailure>,
) -> (Option<Vec<u8>>, BTreeSet<String>) {
    match check_module_capabilities_wasm(&spec.capabilities, module, 0) {
        Ok(msgs) => failures.extend(
            msgs.into_iter()
                .map(|m| VerifyFailure::new("capabilities", m)),
        ),
        Err(e) => failures.push(VerifyFailure::new("capabilities", e)),
    }
    if !spec.routes.is_empty() {
        validate_routes(spec, failures);
    }
    let invs = (!spec.invariants.is_empty() || !inherited.is_empty()).then(|| {
        let mut w = TlvWriter::with_capacity(
            4 + spec.invariants_overlay_entries.len() + inherited.len() * 32,
        );
        w.push_u32(spec.invariants.len() + inherited.len());
        w.push_raw(&spec.invariants_overlay_entries);
        for (ty, expr) in inherited {
            w.push_u16_str(ty);
            w.push_u32_str(expr);
        }
        w.into_vec()
    });
    let mut exports = BTreeSet::new();
    for exp in &spec.exports {
        if !exports.insert(exp.name.clone()) {
            failures.push(VerifyFailure::new(
                "exports",
                format!("duplicate export '{}'", exp.name),
            ));
        }
    }
    (invs, exports)
}
type PreparedModule = (Module, Option<BTreeSet<String>>, Vec<(String, String)>);

fn prepare_effective_module(
    spec: &Spec,
    module: &Module,
    cfg: &VerifyConfig,
) -> Result<PreparedModule, Vec<VerifyFailure>> {
    let eff_smt = cfg
        .smt_mode
        .or(spec.budget.smt_mode)
        .unwrap_or(SmtMode::Int);
    if !spec.v02_imports_tlv.is_empty() {
        crate::spec::policy::verify_spec_imports(
            spec,
            cfg.spec_path.as_deref(),
            cfg.attestations_path.as_deref(),
            eff_smt,
        )?;
    }
    if !spec.v03_seq_meta_tlv.is_empty() {
        crate::spec::policy::verify_sequence_participants(
            spec,
            &module.name,
            cfg.spec_path.as_deref(),
            &cfg.plate_search_roots,
        )?;
    }
    if spec.deps.is_empty() && spec.bindings.is_empty() && spec.v02_implements_tlv.is_empty() {
        return Ok((module.clone(), None, Vec::new()));
    }
    let linked = resolve_and_link_with_z3(spec, module, &cfg.plate_search_roots, &cfg.z3)?;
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
    let ok = match outcome {
        CompileVerifyOutcome::CheckFailed => {
            push_check_failures(check, "check", None, failures);
            false
        }
        CompileVerifyOutcome::OverlayFailed(msgs) => {
            failures.extend(
                msgs.iter()
                    .map(|m| VerifyFailure::new("exports", m.clone())),
            );
            false
        }
        CompileVerifyOutcome::ContractCheckFailed(c_check) => {
            push_check_failures(c_check, "exports", Some("spec contract error"), failures);
            false
        }
        CompileVerifyOutcome::Ok => true,
    };
    failures.extend(cap_failures);
    ok
}
fn push_check_failures(
    check: &SelfHostCheckOutput,
    stage: &str,
    prefix: Option<&str>,
    failures: &mut Vec<VerifyFailure>,
) {
    for d in &check.diagnostics {
        let msg = prefix.map_or_else(
            || d.format_with_prefix(None, true),
            |p| {
                let h = format!("{p} ({}:{}): {}", d.span.line, d.span.col, d.message);
                d.snippet
                    .as_deref()
                    .map_or(h.clone(), |s| format!("{h}\n{s}"))
            },
        );
        failures.push(VerifyFailure::new(stage, msg));
    }
}
fn collect_proof_failures(
    smt_report: Option<Result<ProofReport, String>>,
    proof_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> (usize, usize, Option<ProofTelemetry>) {
    let report = match smt_report {
        Some(Ok(r)) => r,
        Some(Err(msg)) => {
            failures.push(VerifyFailure::new("proof", msg));
            return (0, 0, None);
        }
        None => {
            failures.push(VerifyFailure::new(
                "proof",
                "verification driver returned no SMT report",
            ));
            return (0, 0, None);
        }
    };
    for ob in report
        .obligations
        .into_iter()
        .filter(|o| o.status != ObligationStatus::Proved)
    {
        let mut message = format!(
            "{} ({}) {}: {}",
            ob.function,
            ob.kind,
            ob.status.failure_label(),
            ob.description
        );
        let args = [
            WasmArg::Bytes(proof_src.as_bytes()),
            WasmArg::Scalar(i64::try_from(ob.span.line).unwrap_or(0)),
            WasmArg::Scalar(i64::try_from(ob.span.col).unwrap_or(0)),
        ];
        if let Ok(raw) = call_cli_bytes("format_source_snippet", &args, 50_000_000)
            && !raw.is_empty()
            && let Ok(snippet) = String::from_utf8(raw)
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
    (report.proved, report.total, report.telemetry)
}
/// Runs complexity checks across a `.trn` file or `.trn/<module>/` directory, returning `(optional_file_label, diag)` pairs.
#[must_use]
pub fn check_path_complexity_diagnostics(
    path: &Path,
    limits: [i64; 5],
) -> Vec<(Option<String>, crate::wasm::SelfHostDiagnostic)> {
    let files: Vec<(Option<String>, PathBuf)> = if path.is_dir() {
        dir_trn_files(path)
            .unwrap_or_default()
            .into_iter()
            .map(|p| (Some(p.display().to_string()), p))
            .collect()
    } else if path.is_file() {
        vec![(None, path.to_path_buf())]
    } else {
        return Vec::new();
    };
    files
        .into_iter()
        .filter_map(|(lbl, p)| {
            let out = check_complexity_self_hosted(&std::fs::read_to_string(&p).ok()?, limits)
                .ok()
                .filter(|o| !o.ok)?;
            Some(out.diagnostics.into_iter().map(move |d| (lbl.clone(), d)))
        })
        .flatten()
        .collect()
}
fn check_local_complexity(
    spec: &Spec,
    module: &Module,
    cfg: &VerifyConfig,
    failures: &mut Vec<VerifyFailure>,
) {
    let limits = budget_complexity_limits(&spec.budget);
    let diags = match cfg.local_source_path.as_deref() {
        Some(p) if p.is_dir() || p.is_file() => check_path_complexity_diagnostics(p, limits),
        _ => check_complexity_self_hosted(&format_module(module), limits)
            .ok()
            .filter(|o| !o.ok)
            .map_or_default(|o| o.diagnostics.into_iter().map(|d| (None, d)).collect()),
    };
    failures.extend(
        diags
            .into_iter()
            .map(|(l, d)| VerifyFailure::new("check", d.format_with_prefix(l.as_deref(), true))),
    );
}
