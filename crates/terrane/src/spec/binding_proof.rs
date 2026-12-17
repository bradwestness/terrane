//! Behavioral subtyping verifier for compile-time DI `## Bindings`:
//! proves that a concrete implementation stays within the interface's `## Permissions` ceiling,
//! matches every exported signature, and satisfies every interface Z3 contract.

use crate::ir::{Module, format_module};
use crate::smt::{ObligationStatus, Z3Config};
use crate::spec::ast::Spec;
use crate::spec::linker::resolve_and_link_with_z3;
use crate::spec::policy::{apply_policy_ceiling, effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::spec::verify::VerifyFailure;
use crate::spec::verify_contracts::{encode_exports_tlv, encode_invariants_tlv};
use crate::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, SmtMode, check_module_caps_self_hosted,
    format_source_snippet, run_compile_verify_self_hosted,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static VERIFIED_BINDINGS: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();

pub(crate) struct BindingTarget<'a> {
    pub(crate) iface_spec: &'a Spec,
    pub(crate) iface_raw: &'a str,
    pub(crate) target_spec: &'a Spec,
    pub(crate) target_spec_raw: &'a str,
    pub(crate) target_mod: &'a Module,
    pub(crate) target_mod_raw: &'a str,
}

/// Verifies behavioral subtyping of `binding.target_spec`/`target_mod` against `binding.iface_spec`:
/// 1. Declared and transitive module capabilities stay within the interface's `## Permissions`.
/// 2. Every interface export exists with exact parameter names, parameter types, and return type.
/// 3. Z3 proves all interface `Given`/`Returns` contracts against the bound implementation.
pub(crate) fn verify_binding_subtyping(
    b: &BindingTarget<'_>,
    unique_roots: &[PathBuf],
    z3: &Z3Config,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let mut ok = check_declared_caps(b.iface_spec, b.target_spec, failures);
    ok &= check_export_signatures(b.iface_spec, b.target_spec, b.target_mod, failures);
    if !ok {
        return false;
    }

    let (linked_mod, proof_targets, inherited_invs) = if b.target_spec.deps.is_empty() {
        (b.target_mod.clone(), None, Vec::new())
    } else {
        match resolve_and_link_with_z3(b.target_spec, b.target_mod, unique_roots, z3) {
            Ok(linked) => (
                linked.module,
                Some(linked.local_functions),
                linked.inherited_invariants,
            ),
            Err(link_fails) => {
                failures.extend(link_fails);
                return false;
            }
        }
    };

    if !check_linked_module_caps(b.iface_spec, b.target_spec, &linked_mod, failures) {
        return false;
    }

    prove_interface_contracts(
        b,
        &linked_mod,
        proof_targets.as_ref(),
        &inherited_invs,
        z3,
        failures,
    )
}

fn check_declared_caps(
    iface_spec: &Spec,
    target_spec: &Spec,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let (_, cap_viols) = apply_policy_ceiling(iface_spec, &iface_spec.name, target_spec);
    let mut ok = true;
    for v in cap_viols {
        if v.message.contains("capability") {
            failures.push(VerifyFailure::new(
                "capabilities",
                format!(
                    "bound implementation '{}' widens interface '{}' capabilities: {}",
                    target_spec.name, iface_spec.name, v.message
                ),
            ));
            ok = false;
        }
    }
    ok
}

fn check_export_signatures(
    iface_spec: &Spec,
    target_spec: &Spec,
    target_mod: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let mut ok = true;
    for iexp in &iface_spec.exports {
        let Some(tfunc) = target_mod.functions.iter().find(|f| f.name == iexp.name) else {
            failures.push(VerifyFailure::new(
                "exports",
                format!(
                    "bound implementation '{}' is missing required interface export '{}'",
                    target_spec.name, iexp.name
                ),
            ));
            ok = false;
            continue;
        };
        let params_match = tfunc.params.len() == iexp.params.len()
            && tfunc
                .params
                .iter()
                .zip(iexp.params.iter())
                .all(|(tp, ip)| tp.name == ip.name && tp.ty == ip.ty);
        if !params_match || tfunc.ret != iexp.ret {
            failures.push(VerifyFailure::new(
                "exports",
                format!(
                    "bound implementation '{}' export '{}' signature does not match interface '{}'",
                    target_spec.name, iexp.name, iface_spec.name
                ),
            ));
            ok = false;
        }
    }
    ok
}

fn check_linked_module_caps(
    iface_spec: &Spec,
    target_spec: &Spec,
    linked_mod: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let iface_cap_flags = pack_cap_flags(&iface_spec.capabilities);
    let mut ok = true;
    for func in &linked_mod.functions {
        let fn_mask = effects_to_mask(&func.effects);
        if fn_mask == 0 {
            continue;
        }
        if let Ok(bad_mask) = check_module_caps_self_hosted(iface_cap_flags, fn_mask)
            && bad_mask != 0
        {
            for eff in mask_to_effects(bad_mask) {
                failures.push(VerifyFailure::new(
                    "capabilities",
                    format!(
                        "bound implementation '{}' function '{}' uses capability '{eff}' outside interface '{}' permissions",
                        target_spec.name, func.name, iface_spec.name
                    ),
                ));
                ok = false;
            }
        }
    }
    ok
}

fn prove_interface_contracts(
    b: &BindingTarget<'_>,
    linked_mod: &Module,
    proof_targets: Option<&BTreeSet<String>>,
    inherited_invs: &[(String, String)],
    z3: &Z3Config,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let cache_key = blake3::hash(
        format!(
            "bind-v1:{}:{}:{}:{}",
            b.iface_raw, b.target_spec_raw, b.target_mod_raw, z3.binary
        )
        .as_bytes(),
    )
    .to_hex()
    .to_string();
    let cache = VERIFIED_BINDINGS.get_or_init(|| Mutex::new(BTreeSet::new()));
    if cache.lock().is_ok_and(|g| g.contains(&cache_key)) {
        return true;
    }

    let mut subtyping_spec = b.target_spec.clone();
    subtyping_spec.exports.clone_from(&b.iface_spec.exports);
    let formatted_src = format_module(linked_mod);
    let invs_tlv = (!subtyping_spec.invariants.is_empty() || !inherited_invs.is_empty())
        .then(|| encode_invariants_tlv(&subtyping_spec, inherited_invs));
    let exports_tlv = encode_exports_tlv(&subtyping_spec);
    let smt_mode = b
        .iface_spec
        .budget
        .smt_mode
        .or(b.target_spec.budget.smt_mode)
        .unwrap_or(SmtMode::Int);

    let req = CompileVerifyRequest {
        module_name: &linked_mod.name,
        mod_src: &formatted_src,
        do_overlay: true,
        do_prove: true,
        do_emit: false,
        invs_tlv: invs_tlv.as_deref(),
        exports_tlv: Some(&exports_tlv),
        filter_exports: None,
        smt_mode,
        proof_targets,
        z3: Some(z3),
    };
    let compiled = match run_compile_verify_self_hosted(&req) {
        Ok(c) => c,
        Err(e) => {
            failures.push(VerifyFailure::new(
                "proof",
                format!(
                    "behavioral subtyping verification failed for '{}' -> '{}': {e}",
                    b.iface_spec.name, b.target_spec.name
                ),
            ));
            return false;
        }
    };
    if !check_compile_outcome(&compiled.outcome, b, failures) {
        return false;
    }

    let proof_src = compiled.contracted_src.as_deref().unwrap_or(&formatted_src);
    let ok = collect_subtyping_smt_report(compiled.smt_report, b, proof_src, failures);
    if ok && let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key);
    }
    ok
}

fn check_compile_outcome(
    outcome: &CompileVerifyOutcome,
    b: &BindingTarget<'_>,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match outcome {
        CompileVerifyOutcome::Ok => true,
        CompileVerifyOutcome::OverlayFailed(msgs) => {
            for m in msgs {
                failures.push(VerifyFailure::new("exports", m.clone()));
            }
            false
        }
        CompileVerifyOutcome::CheckFailed | CompileVerifyOutcome::ContractCheckFailed(_) => {
            failures.push(VerifyFailure::new(
                "check",
                format!(
                    "bound implementation '{}' failed static check against interface '{}'",
                    b.target_spec.name, b.iface_spec.name
                ),
            ));
            false
        }
    }
}

fn collect_subtyping_smt_report(
    smt_report: Option<Result<crate::smt::ProofReport, String>>,
    b: &BindingTarget<'_>,
    proof_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let Some(smt_res) = smt_report else {
        failures.push(VerifyFailure::new(
            "proof",
            "behavioral subtyping verifier returned no SMT report".to_owned(),
        ));
        return false;
    };
    match smt_res {
        Ok(report) => {
            let mut all_proved = true;
            for ob in report.obligations {
                if ob.status != ObligationStatus::Proved {
                    let mut msg = format!(
                        "bound implementation '{}' violates interface '{}' contract on {} ({}) {}: {}",
                        b.target_spec.name,
                        b.iface_spec.name,
                        ob.function,
                        ob.kind,
                        ob.status.failure_label(),
                        ob.description
                    );
                    if let Some(snippet) =
                        format_source_snippet(proof_src, ob.span.line, ob.span.col)
                    {
                        msg.push('\n');
                        msg.push_str(&snippet);
                    }
                    failures.push(VerifyFailure {
                        stage: "proof".to_owned(),
                        message: msg,
                        witness: ob.counterexample,
                    });
                    all_proved = false;
                }
            }
            all_proved
        }
        Err(e) => {
            failures.push(VerifyFailure::new("proof", e));
            false
        }
    }
}
