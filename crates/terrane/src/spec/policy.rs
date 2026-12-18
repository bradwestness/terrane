//! Monotonic capability and budget ceiling composition for directory-level `_plate.trn.v.md`
//! manifests, backed by Terrane's self-hosted `cli.wasm::compose_{policy_chain,ancestor_plates}`.

use crate::ir::{Effect, Module};
use crate::spec::ast::{Budget, CapabilityPolicy, Spec};
use crate::spec::plate::PLATE_FILENAME;
use crate::spec::plate_plan::unpack_policy_and_budget;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{WasmArg, call_cli_bytes};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const POLICY_FUEL: u64 = 200_000_000;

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

/// Validates allow/deny conflicts and per-function effect masks against `policy` via
/// self-hosted `cli.wasm::check_module_capabilities` (`mode`: `0 = verify`, `1 = plate_enforce`).
pub(crate) fn check_module_capabilities_wasm(
    policy: &CapabilityPolicy,
    module: &Module,
    mode: u8,
) -> Result<Vec<String>, String> {
    let mut w = TlvWriter::with_capacity(64 + module.functions.len() * 24);
    w.push_i64(pack_cap_flags(policy));
    w.push_u8(mode);
    w.push_u32(module.functions.len());
    for f in &module.functions {
        w.push_u32_str(&f.name);
        w.push_u16_raw(effects_to_mask(&f.effects));
    }
    let raw = call_cli_bytes(
        "check_module_capabilities",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    )
    .map_err(|e| format!("self-hosted cli.wasm::check_module_capabilities failed: {e}"))?;
    let Some((&0, rest)) = raw.split_first() else {
        return Err(String::from_utf8_lossy(raw.get(1..).unwrap_or(&[])).into_owned());
    };
    let mut r = TlvReader::new(rest, "check_module_capabilities");
    r.read_str_list().map_err(|e| e.to_string())
}

fn push_spec_hdr9(w: &mut TlvWriter, spec: &Spec) {
    let smt_bits = match spec.budget.smt_mode {
        Some(mode) => (mode.as_i64() << 33) | (1i64 << 35),
        None => 0,
    };
    w.push_i64(pack_cap_flags(&spec.capabilities) | smt_bits);
    w.push_i64(
        spec.budget
            .max_wasm_bytes
            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
    );
    w.push_i64(spec.budget.max_arena_bytes.map_or(-1, i64::from));
    w.push_i64(
        spec.budget
            .max_fuel
            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
    );
    w.push_i64(spec.budget.max_fn_params.map_or(-1, i64::from));
    w.push_i64(spec.budget.max_fn_branches.map_or(-1, i64::from));
    w.push_i64(spec.budget.max_loop_depth.map_or(-1, i64::from));
    w.push_i64(spec.budget.max_fn_lines.map_or(-1, i64::from));
    w.push_i64(spec.budget.max_file_lines.map_or(-1, i64::from));
}

fn read_hdr9(r: &mut TlvReader<'_>) -> Result<(CapabilityPolicy, Budget), String> {
    let e = |err: crate::wasm::RuntimeError| err.to_string();
    let (caps, mut budget) = unpack_policy_and_budget(
        r.read_i64().map_err(e)?,
        r.read_i64().map_err(e)?,
        r.read_i64().map_err(e)?,
        r.read_i64().map_err(e)?,
    );
    let opt = |v: i64| (v >= 0).then(|| u32::try_from(v).unwrap_or(u32::MAX));
    budget.max_fn_params = opt(r.read_i64().map_err(e)?);
    budget.max_fn_branches = opt(r.read_i64().map_err(e)?);
    budget.max_loop_depth = opt(r.read_i64().map_err(e)?);
    budget.max_fn_lines = opt(r.read_i64().map_err(e)?);
    budget.max_file_lines = opt(r.read_i64().map_err(e)?);
    Ok((caps, budget))
}

fn read_violations(r: &mut TlvReader<'_>) -> Result<Vec<VerifyFailure>, String> {
    let msgs = r.read_str_list().map_err(|e| e.to_string())?;
    Ok(msgs
        .into_iter()
        .map(|m| VerifyFailure::new("policy", m))
        .collect())
}

/// Applies an ancestor policy ceiling onto `child` via self-hosted `cli.wasm::compose_policy_chain`,
/// returning the tightened effective [`Spec`] and any monotonic policy violation failures.
#[must_use]
pub fn apply_policy_ceiling(
    policy: &Spec,
    policy_label: &str,
    child: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let mut effective = child.clone();
    let mut w = TlvWriter::with_capacity(200);
    w.push_u32(1);
    w.push_u32_str(policy_label);
    push_spec_hdr9(&mut w, policy);
    w.push_u8(1);
    push_spec_hdr9(&mut w, child);

    let raw = match call_cli_bytes(
        "compose_policy_chain",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    ) {
        Ok(b) => b,
        Err(e) => {
            return (
                effective,
                vec![VerifyFailure::new(
                    "policy",
                    format!("self-hosted cli.wasm::compose_policy_chain failed: {e}"),
                )],
            );
        }
    };
    let Some((&0, rest)) = raw.split_first() else {
        let msg = String::from_utf8_lossy(raw.get(1..).unwrap_or(&[])).into_owned();
        return (effective, vec![VerifyFailure::new("policy", msg)]);
    };
    let mut r = TlvReader::new(rest, "compose_policy_chain");
    let Ok((caps, budget)) = read_hdr9(&mut r) else {
        return (effective, Vec::new());
    };
    let violations = read_violations(&mut r).unwrap_or_default();
    effective.capabilities = caps;
    effective.budget = budget;
    if !policy.bindings.is_empty() {
        let mut merged = policy.bindings.clone();
        for (k, v) in &child.bindings {
            merged.insert(k.clone(), v.clone());
        }
        effective.bindings = merged;
    }
    (effective, violations)
}

/// Collects ancestor `_plate.trn.v.md` files from `start_dir` upward (outermost first).
#[must_use]
pub fn ancestor_plate_files(start_dir: &Path) -> Vec<PathBuf> {
    let mut chain = Vec::new();
    let mut cur = Some(start_dir);
    while let Some(dir) = cur {
        let candidate = dir.join(PLATE_FILENAME);
        if candidate.is_file() {
            chain.push(candidate);
        }
        cur = dir.parent().filter(|p| !p.as_os_str().is_empty());
    }
    chain.reverse();
    chain
}

struct AncestorPlateResult {
    had_any: bool,
    caps: CapabilityPolicy,
    budget: Budget,
    viols: Vec<VerifyFailure>,
    bindings: BTreeMap<String, String>,
}

fn run_ancestor_plates_wasm(
    files: &[PathBuf],
    child: Option<&Spec>,
) -> Option<AncestorPlateResult> {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u32(files.len());
    for p in files {
        let raw = std::fs::read(p).unwrap_or_default();
        w.push_u32_str(&p.display().to_string());
        w.push_u32_bytes(&raw);
    }
    w.push_u8(u8::from(child.is_some()));
    if let Some(c) = child {
        push_spec_hdr9(&mut w, c);
    }
    let out = call_cli_bytes(
        "compose_ancestor_plates",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    )
    .ok()?;
    let (&0, rest) = out.split_first()? else {
        return None;
    };
    let mut r = TlvReader::new(rest, "compose_ancestor_plates");
    let had_any = r.read_u8().ok()? != 0;
    let (caps, budget) = read_hdr9(&mut r).ok()?;
    let viols = read_violations(&mut r).ok()?;
    let bcnt = r.read_u32().ok()?;
    let mut bindings = BTreeMap::new();
    for _ in 0..bcnt {
        if let (Ok(k), Ok(v)) = (r.read_str(), r.read_str()) {
            bindings.insert(k, v);
        }
    }
    Some(AncestorPlateResult {
        had_any,
        caps,
        budget,
        viols,
        bindings,
    })
}

/// Resolves effective ancestor `_plate.trn.v.md` complexity limits (`[params, branches, loop_depth, fn_lines, file_lines]`, `0` = default)
/// for a standalone `.trn` path (used by `terrane check`).
#[must_use]
pub fn resolve_ancestor_complexity_limits(path: &Path) -> [i64; 5] {
    let start_dir = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    let Some(dir) = start_dir else {
        return [0; 5];
    };
    let files = ancestor_plate_files(dir);
    if files.is_empty() {
        return [0; 5];
    }
    run_ancestor_plates_wasm(&files, None)
        .filter(|r| r.had_any)
        .map_or([0; 5], |r| budget_complexity_limits(&r.budget))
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

pub(crate) fn collect_ancestor_bindings_map(start_dir: &Path) -> BTreeMap<String, String> {
    let files = ancestor_plate_files(start_dir);
    if files.is_empty() {
        return BTreeMap::new();
    }
    run_ancestor_plates_wasm(&files, None).map_or_default(|r| r.bindings)
}

/// Applies all ancestor `_plate.trn.v.md` manifests (outermost -> innermost) above `spec_path`
/// onto `spec`, returning the tightened effective spec and any monotonic ceiling violations.
#[must_use]
pub fn apply_ancestor_plate_ceilings(spec_path: &Path, spec: &Spec) -> (Spec, Vec<VerifyFailure>) {
    let Some(start_dir) = spec_path.parent() else {
        return (spec.clone(), Vec::new());
    };
    let files = ancestor_plate_files(start_dir);
    if files.is_empty() {
        return (spec.clone(), Vec::new());
    }
    let Some(mut res) = run_ancestor_plates_wasm(&files, Some(spec)) else {
        return (spec.clone(), Vec::new());
    };
    if !res.had_any {
        return (spec.clone(), Vec::new());
    }
    let mut effective = spec.clone();
    effective.capabilities = res.caps;
    effective.budget = res.budget;
    if !res.bindings.is_empty() {
        for (k, v) in &spec.bindings {
            res.bindings.insert(k.clone(), v.clone());
        }
        effective.bindings = res.bindings;
    }
    (effective, res.viols)
}
