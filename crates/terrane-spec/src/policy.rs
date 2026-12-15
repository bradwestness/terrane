//! Monotonic capability and budget ceiling composition for directory-level `_policy.trn.md`
//! files, backed by Terrane's self-hosted `compiler/bootstrap/plate_linker.wasm`.

use crate::ast::{CapabilityPolicy, Spec};
use crate::verify::VerifyFailure;
use std::collections::BTreeSet;
use terrane_ir::Effect;
use terrane_wasm::apply_policy_ceiling_self_hosted;

/// Reserved filename for directory-level capability and budget ceilings.
pub const POLICY_FILENAME: &str = "_policy.trn.md";

/// Encodes a set of Terrane [`Effect`]s into `plate_linker.wasm`'s 16-bit capability bitmask.
#[must_use]
pub(crate) fn effects_to_mask(effs: &BTreeSet<Effect>) -> u16 {
    let mut mask = 0u16;
    for e in effs {
        mask |= match e {
            Effect::Alloc => 1,
            Effect::Io => 2,
            Effect::Clock => 4,
            Effect::Rng => 8,
            Effect::Async => 16,
            Effect::Fs => 32,
            Effect::Http => 64,
            Effect::Db => 128,
            Effect::Net => 256,
        };
    }
    mask
}

/// Decodes `plate_linker.wasm`'s 16-bit capability bitmask into a sorted set of [`Effect`]s.
#[must_use]
pub(crate) fn mask_to_effects(mask: u16) -> BTreeSet<Effect> {
    let mut out = BTreeSet::new();
    if (mask & 1) != 0 {
        out.insert(Effect::Alloc);
    }
    if (mask & 2) != 0 {
        out.insert(Effect::Io);
    }
    if (mask & 4) != 0 {
        out.insert(Effect::Clock);
    }
    if (mask & 8) != 0 {
        out.insert(Effect::Rng);
    }
    if (mask & 16) != 0 {
        out.insert(Effect::Async);
    }
    if (mask & 32) != 0 {
        out.insert(Effect::Fs);
    }
    if (mask & 64) != 0 {
        out.insert(Effect::Http);
    }
    if (mask & 128) != 0 {
        out.insert(Effect::Db);
    }
    if (mask & 256) != 0 {
        out.insert(Effect::Net);
    }
    out
}

/// Packs a [`CapabilityPolicy`] into `plate_linker.wasm`'s 16-bit `cap_flags` word
/// (`has_allowlist | (allow << 1) | (deny << 17)`).
#[must_use]
pub(crate) fn pack_cap_flags(policy: &CapabilityPolicy) -> i64 {
    let has_allow = i64::from(policy.has_allowlist);
    let allow = i64::from(effects_to_mask(&policy.allow));
    let deny = i64::from(effects_to_mask(&policy.deny));
    has_allow | (allow << 1) | (deny << 17)
}

fn spec_to_linker_header(spec: &Spec) -> [i64; 16] {
    let mut hdr = [0i64; 16];
    let smt_bits = match spec.budget.smt_mode {
        Some(mode) => (mode.as_i64() << 33) | (1i64 << 35),
        None => 0,
    };
    hdr[4] = pack_cap_flags(&spec.capabilities) | smt_bits;
    hdr[5] = spec
        .budget
        .max_wasm_bytes
        .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX));
    hdr[6] = spec.budget.max_arena_bytes.map_or(-1, i64::from);
    hdr[7] = spec
        .budget
        .max_fuel
        .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX));
    hdr
}

/// Applies an ancestor policy ceiling onto `child` using `compiler/bootstrap/plate_linker.wasm`,
/// returning the tightened effective [`Spec`] and any monotonic policy violation failures.
#[must_use]
pub fn apply_policy_ceiling(
    policy: &Spec,
    policy_label: &str,
    child: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let mut violations = Vec::new();
    let mut effective = child.clone();

    let policy_hdr = spec_to_linker_header(policy);
    let child_hdr = spec_to_linker_header(child);
    let res = match apply_policy_ceiling_self_hosted(&policy_hdr, &child_hdr) {
        Ok(r) => r,
        Err(e) => {
            violations.push(policy_failure(format!(
                "self-hosted plate_linker.wasm failed: {e}"
            )));
            return (effective, violations);
        }
    };

    for eff in mask_to_effects(res.offending_cap_mask) {
        if policy.capabilities.deny.contains(&eff) {
            violations.push(policy_failure(format!(
                "spec allows capability '{eff}' which is denied by ancestor policy '{policy_label}'"
            )));
        } else {
            violations.push(policy_failure(format!(
                "spec allows capability '{eff}' which exceeds allowlist of ancestor policy '{policy_label}'"
            )));
        }
    }
    if (res.offending_budget_mask & 1) != 0
        && let (Some(c_max), Some(p_max)) =
            (child.budget.max_wasm_bytes, policy.budget.max_wasm_bytes)
    {
        violations.push(policy_failure(format!(
            "spec max_wasm_bytes ({c_max}) exceeds ancestor policy '{policy_label}' ceiling ({p_max})"
        )));
    }
    if (res.offending_budget_mask & 2) != 0
        && let (Some(c_max), Some(p_max)) =
            (child.budget.max_arena_bytes, policy.budget.max_arena_bytes)
    {
        violations.push(policy_failure(format!(
            "spec max_arena_bytes ({c_max}) exceeds ancestor policy '{policy_label}' ceiling ({p_max})"
        )));
    }
    if (res.offending_budget_mask & 4) != 0
        && let (Some(c_max), Some(p_max)) = (child.budget.max_fuel, policy.budget.max_fuel)
    {
        violations.push(policy_failure(format!(
            "spec max_fuel ({c_max}) exceeds ancestor policy '{policy_label}' ceiling ({p_max})"
        )));
    }
    if (res.offending_budget_mask & 8) != 0
        && let (Some(c_mode), Some(p_mode)) = (child.budget.smt_mode, policy.budget.smt_mode)
    {
        violations.push(policy_failure(format!(
            "spec overflow mode '{c_mode}' conflicts with or weakens ancestor policy '{policy_label}' mode '{p_mode}'"
        )));
    }

    effective.capabilities.has_allowlist = res.effective_has_allowlist;
    effective.capabilities.allow = mask_to_effects(res.effective_allow_mask);
    effective.capabilities.deny = mask_to_effects(res.effective_deny_mask);
    effective.budget.max_wasm_bytes = res.effective_max_wasm_bytes;
    effective.budget.max_arena_bytes = res.effective_max_arena_bytes;
    effective.budget.max_fuel = res.effective_max_fuel;
    effective.budget.smt_mode = res
        .effective_smt_mode_explicit
        .then_some(res.effective_smt_mode);

    (effective, violations)
}

fn policy_failure(message: String) -> VerifyFailure {
    VerifyFailure {
        stage: "policy".to_owned(),
        message,
        witness: None,
    }
}
