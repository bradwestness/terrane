//! Monotonic capability and budget ceiling composition for directory-level `_policy.trnspec.md`
//! and `_policy.trnspec` files.

use crate::ast::{Budget, CapabilityPolicy, Spec};
use crate::verify::VerifyFailure;

/// Reserved Markdown filename for directory-level capability and budget ceilings.
pub const POLICY_FILENAME: &str = "_policy.trnspec.md";

/// Reserved compact-DSL filename for directory-level capability and budget ceilings.
pub const POLICY_TRNSPEC_FILENAME: &str = "_policy.trnspec";

/// Applies an ancestor policy ceiling onto `child`, returning the tightened effective [`Spec`]
/// and any monotonic policy violation failures (e.g. a child attempting to widen capabilities
/// or budgets forbidden by an ancestor policy).
#[must_use]
pub fn apply_policy_ceiling(
    policy: &Spec,
    policy_label: &str,
    child: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let mut violations = Vec::new();
    let mut effective = child.clone();

    enforce_cap_ceiling(
        &policy.capabilities,
        policy_label,
        &child.capabilities,
        &mut effective.capabilities,
        &mut violations,
    );
    enforce_budget_ceiling(
        &policy.budget,
        policy_label,
        &child.budget,
        &mut effective.budget,
        &mut violations,
    );

    (effective, violations)
}

fn enforce_cap_ceiling(
    policy: &CapabilityPolicy,
    policy_label: &str,
    child: &CapabilityPolicy,
    effective: &mut CapabilityPolicy,
    violations: &mut Vec<VerifyFailure>,
) {
    for eff in &child.allow {
        if policy.deny.contains(eff) {
            violations.push(policy_failure(format!(
                "spec allows capability '{eff}' which is denied by ancestor policy '{policy_label}'"
            )));
        } else if policy.has_allowlist && !policy.allow.contains(eff) {
            violations.push(policy_failure(format!(
                "spec allows capability '{eff}' which exceeds allowlist of ancestor policy '{policy_label}'"
            )));
        }
    }

    effective.deny.extend(policy.deny.iter().copied());
    if policy.has_allowlist {
        if effective.has_allowlist {
            effective.allow.retain(|e| policy.allow.contains(e));
        } else {
            effective.has_allowlist = true;
            effective.allow.clone_from(&policy.allow);
        }
    }
    effective.allow.retain(|e| !effective.deny.contains(e));
}

fn enforce_budget_ceiling(
    policy: &Budget,
    policy_label: &str,
    child: &Budget,
    effective: &mut Budget,
    violations: &mut Vec<VerifyFailure>,
) {
    effective.max_wasm_bytes = clamp_budget(
        "max_wasm_bytes",
        policy.max_wasm_bytes,
        child.max_wasm_bytes,
        policy_label,
        violations,
    );
    effective.max_arena_bytes = clamp_budget(
        "max_arena_bytes",
        policy.max_arena_bytes,
        child.max_arena_bytes,
        policy_label,
        violations,
    );
    effective.max_fuel = clamp_budget(
        "max_fuel",
        policy.max_fuel,
        child.max_fuel,
        policy_label,
        violations,
    );
}

fn clamp_budget<T: Copy + Ord + std::fmt::Display>(
    field: &str,
    policy_max: Option<T>,
    child_max: Option<T>,
    policy_label: &str,
    violations: &mut Vec<VerifyFailure>,
) -> Option<T> {
    let Some(p_max) = policy_max else {
        return child_max;
    };
    if let Some(c_max) = child_max
        && c_max > p_max
    {
        violations.push(policy_failure(format!(
            "spec {field} ({c_max}) exceeds ancestor policy '{policy_label}' ceiling ({p_max})"
        )));
    }
    Some(child_max.map_or(p_max, |c| c.min(p_max)))
}

fn policy_failure(message: String) -> VerifyFailure {
    VerifyFailure {
        stage: "policy".to_owned(),
        message,
        witness: None,
    }
}
