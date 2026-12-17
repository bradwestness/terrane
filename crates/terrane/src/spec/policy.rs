//! Monotonic capability and budget ceiling composition for directory-level `_plate.trn.v.md`
//! manifests, backed by Terrane's self-hosted `compiler/bootstrap/plate_linker.wasm`.

use crate::ir::Effect;
use crate::spec::ast::{Budget, CapabilityPolicy, Spec};
use crate::spec::verify::VerifyFailure;
use crate::wasm::apply_policy_ceiling_self_hosted;
use std::collections::BTreeSet;

/// Default structural complexity ceilings enforced when a Plate does not declare an override.
pub const DEFAULT_MAX_FN_PARAMS: u32 = 8;
/// Default maximum decision branches (`if`/`elif`/`case`/`while`/`loop`) per function.
pub const DEFAULT_MAX_FN_BRANCHES: u32 = 30;
/// Default maximum nested loop depth per function.
pub const DEFAULT_MAX_LOOP_DEPTH: u32 = 3;
/// Default maximum source lines per function.
pub const DEFAULT_MAX_FN_LINES: u32 = 150;
/// Default maximum source lines per `.trn` file.
pub const DEFAULT_MAX_FILE_LINES: u32 = 600;

const EFFECT_BITS: [(Effect, u16); 11] = [
    (Effect::Alloc, 1),
    (Effect::Io, 2),
    (Effect::Clock, 4),
    (Effect::Rng, 8),
    (Effect::Async, 16),
    (Effect::Fs, 32),
    (Effect::Http, 64),
    (Effect::Db, 128),
    (Effect::Net, 256),
    (Effect::Smt, 512),
    (Effect::Wasm, 1024),
];

/// Encodes a set of Terrane [`Effect`]s into `plate_linker.wasm`'s 16-bit capability bitmask.
#[must_use]
pub(crate) fn effects_to_mask(effs: &BTreeSet<Effect>) -> u16 {
    EFFECT_BITS
        .iter()
        .filter(|(e, _)| effs.contains(e))
        .fold(0u16, |acc, (_, b)| acc | b)
}

/// Decodes `plate_linker.wasm`'s 16-bit capability bitmask into a sorted set of [`Effect`]s.
#[must_use]
pub(crate) fn mask_to_effects(mask: u16) -> BTreeSet<Effect> {
    EFFECT_BITS
        .iter()
        .filter(|(_, b)| (mask & b) != 0)
        .map(|(e, _)| *e)
        .collect()
}

/// Packs a [`CapabilityPolicy`] into `plate_linker.wasm`'s 16-bit `cap_flags` word
/// (`has_allowlist | (allow << 1) | (deny << 17)`).
#[must_use]
pub fn pack_cap_flags(policy: &CapabilityPolicy) -> i64 {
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
    let checks = [
        (
            1,
            "max_wasm_bytes",
            child.budget.max_wasm_bytes.map(|v| v as u64),
            policy.budget.max_wasm_bytes.map(|v| v as u64),
        ),
        (
            2,
            "max_arena_bytes",
            child.budget.max_arena_bytes.map(u64::from),
            policy.budget.max_arena_bytes.map(u64::from),
        ),
        (4, "max_fuel", child.budget.max_fuel, policy.budget.max_fuel),
    ];
    for (bit, name, c_opt, p_opt) in checks {
        if (res.offending_budget_mask & bit) != 0
            && let (Some(c_max), Some(p_max)) = (c_opt, p_opt)
        {
            violations.push(policy_failure(format!(
                "spec {name} ({c_max}) exceeds ancestor policy '{policy_label}' ceiling ({p_max})"
            )));
        }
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
    compose_complexity_budgets(
        &policy.budget,
        policy_label,
        &child.budget,
        &mut effective.budget,
        &mut violations,
    );

    // Inherit ancestor `## Bindings` (child bindings override ancestor bindings for the same interface).
    if !policy.bindings.is_empty() {
        let mut merged = policy.bindings.clone();
        for (k, v) in &child.bindings {
            merged.insert(k.clone(), v.clone());
        }
        effective.bindings = merged;
    }

    (effective, violations)
}

fn policy_failure(message: String) -> VerifyFailure {
    VerifyFailure::new("policy", message)
}

fn compose_one_limit(
    p_opt: Option<u32>,
    c_opt: Option<u32>,
    default_val: u32,
    name: &str,
    policy_label: &str,
    violations: &mut Vec<VerifyFailure>,
) -> Option<u32> {
    let p_eff = p_opt.unwrap_or(default_val);
    match c_opt {
        Some(c) if c > p_eff => {
            violations.push(policy_failure(format!(
                "spec {name} ({c}) exceeds ancestor policy '{policy_label}' ceiling ({p_eff})"
            )));
            Some(p_eff)
        }
        Some(c) => Some(c),
        None => p_opt,
    }
}

pub(crate) fn compose_complexity_budgets(
    policy: &Budget,
    policy_label: &str,
    child: &Budget,
    effective: &mut Budget,
    violations: &mut Vec<VerifyFailure>,
) {
    let slots = [
        (
            policy.max_fn_params,
            child.max_fn_params,
            &mut effective.max_fn_params,
            DEFAULT_MAX_FN_PARAMS,
            "max_fn_params",
        ),
        (
            policy.max_fn_branches,
            child.max_fn_branches,
            &mut effective.max_fn_branches,
            DEFAULT_MAX_FN_BRANCHES,
            "max_fn_branches",
        ),
        (
            policy.max_loop_depth,
            child.max_loop_depth,
            &mut effective.max_loop_depth,
            DEFAULT_MAX_LOOP_DEPTH,
            "max_loop_depth",
        ),
        (
            policy.max_fn_lines,
            child.max_fn_lines,
            &mut effective.max_fn_lines,
            DEFAULT_MAX_FN_LINES,
            "max_fn_lines",
        ),
        (
            policy.max_file_lines,
            child.max_file_lines,
            &mut effective.max_file_lines,
            DEFAULT_MAX_FILE_LINES,
            "max_file_lines",
        ),
    ];
    for (p_opt, c_opt, dst, default_val, name) in slots {
        *dst = compose_one_limit(p_opt, c_opt, default_val, name, policy_label, violations);
    }
}

/// Composes an outermost -> innermost chain of ancestor complexity ceilings onto `leaf`.
pub(crate) fn apply_complexity_chain(
    ancestors: &[(String, Budget)],
    leaf: &mut Budget,
) -> Vec<VerifyFailure> {
    let Some((first_lbl, first_b)) = ancestors.first() else {
        return Vec::new();
    };
    let mut violations = Vec::new();
    let mut composed = first_b.clone();
    let mut composed_label = first_lbl.as_str();
    for (label, child_b) in &ancestors[1..] {
        let mut next = composed.clone();
        compose_complexity_budgets(
            &composed,
            composed_label,
            child_b,
            &mut next,
            &mut violations,
        );
        composed = next;
        composed_label = label.as_str();
    }
    let child_snapshot = leaf.clone();
    compose_complexity_budgets(
        &composed,
        composed_label,
        &child_snapshot,
        leaf,
        &mut violations,
    );
    violations
}

/// Composes an outermost -> innermost chain of ancestor `_plate.trn.v.md` specs into a single
/// effective ancestor ceiling, then applies it onto `leaf`.
///
/// Composing ancestors first ensures a leaf spec that omits `## Permissions` inherits its
/// immediate Plate's narrowed allowlist rather than transiently inheriting a broader grandparent
/// meta-plate allowlist.
#[must_use]
pub(crate) fn apply_policy_chain(
    ancestors: &[(String, Spec)],
    leaf: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let Some((_, first)) = ancestors.first() else {
        return (leaf.clone(), Vec::new());
    };
    let mut violations = Vec::new();
    let mut composed = first.clone();
    let mut composed_label = ancestors[0].0.clone();
    for (label, child_pol) in &ancestors[1..] {
        let (next, viols) = apply_policy_ceiling(&composed, &composed_label, child_pol);
        violations.extend(viols);
        composed = next;
        composed_label.clone_from(label);
    }
    let (effective, leaf_viols) = apply_policy_ceiling(&composed, &composed_label, leaf);
    violations.extend(leaf_viols);
    (effective, violations)
}

pub(crate) fn ancestor_plate_specs(start_dir: &std::path::Path) -> Vec<(String, Spec)> {
    let mut chain = Vec::new();
    let mut cur = Some(start_dir);
    while let Some(dir) = cur {
        let candidate = dir.join(crate::spec::plate::PLATE_FILENAME);
        if candidate.is_file() {
            chain.push(candidate);
        }
        cur = dir.parent().filter(|p| !p.as_os_str().is_empty());
    }
    chain.reverse();
    chain
        .into_iter()
        .filter_map(|p| {
            let raw = std::fs::read_to_string(&p).ok()?;
            let pol = crate::spec::markdown::parse_markdown_spec(&raw).ok()?;
            Some((p.display().to_string(), pol))
        })
        .collect()
}

/// Resolves effective ancestor `_plate.trn.v.md` complexity limits (`[params, branches, loop_depth, fn_lines, file_lines]`, `0` = default)
/// for a standalone `.trn` path (used by `terrane check`).
#[must_use]
pub fn resolve_ancestor_complexity_limits(path: &std::path::Path) -> [i64; 5] {
    let Some(start_dir) = (if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    }) else {
        return [0; 5];
    };
    let ancestors: Vec<(String, Budget)> = ancestor_plate_specs(start_dir)
        .into_iter()
        .map(|(l, s)| (l, s.budget))
        .collect();
    let mut eff = Budget::default();
    let _ = apply_complexity_chain(&ancestors, &mut eff);
    budget_complexity_limits(&eff)
}

/// Packs a [`Budget`]'s five complexity limits into `[params, branches, loop_depth, fn_lines, file_lines]` (`0` = default).
#[must_use]
pub(crate) fn budget_complexity_limits(budget: &Budget) -> [i64; 5] {
    [
        i64::from(budget.max_fn_params.unwrap_or(0)),
        i64::from(budget.max_fn_branches.unwrap_or(0)),
        i64::from(budget.max_loop_depth.unwrap_or(0)),
        i64::from(budget.max_fn_lines.unwrap_or(0)),
        i64::from(budget.max_file_lines.unwrap_or(0)),
    ]
}

/// Applies all ancestor `_plate.trn.v.md` manifests (outermost -> innermost) above `spec_path`
/// onto `spec`, returning the tightened effective spec and any monotonic ceiling violations.
#[must_use]
pub fn apply_ancestor_plate_ceilings(
    spec_path: &std::path::Path,
    spec: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let Some(start_dir) = spec_path.parent() else {
        return (spec.clone(), Vec::new());
    };
    let ancestors = ancestor_plate_specs(start_dir);
    apply_policy_chain(&ancestors, spec)
}
