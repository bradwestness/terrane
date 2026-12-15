//! Spec-authoritative export signature validation and contract overlay (`req`/`ens`)
//! preventing implementations from weakening or omitting `.trn.md` contracts.

use crate::ast::{ExportSpec, Spec};
use crate::eval::subst_vars;
use crate::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::Module;
use terrane_wasm::check_module_self_hosted;

pub(crate) fn check_contracted_module(
    contracted: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match check_module_self_hosted(contracted) {
        Ok(check) if check.ok => true,
        Ok(check) => {
            for d in check.diagnostics {
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message: format!(
                        "spec contract error ({}:{}): {}",
                        d.span.line, d.span.col, d.message
                    ),
                    witness: None,
                });
            }
            false
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("spec contract check failed: {e}"),
                witness: None,
            });
            false
        }
    }
}

pub(crate) fn overlay_spec_contracts(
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
