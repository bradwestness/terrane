//! Monotonic capability/budget ceiling composition and compile-time DI (`## Interface` + `## Bindings`)
//! resolution, backed by self-hosted `cli.wasm`.

use crate::ir::{Effect, Module};
use crate::smt::Z3Config;
use crate::spec::ast::{Budget, CapabilityPolicy, Spec};
use crate::spec::plate::PLATE_FILENAME;
use crate::spec::plate_plan::unpack_policy_and_budget;
use crate::spec::verify::VerifyFailure;
use crate::wasm::bootstrap::{
    PASS_CHECKER, PASS_LEXER, PASS_PARSER, PASS_SPEC_VERIFY, PASS_VCGEN, active_seed,
};
use crate::wasm::self_host_orch::CLI_VERIFY_CAP_MASK;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, run_wasm_args,
};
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

#[must_use]
pub(crate) fn effects_to_mask(effs: &BTreeSet<Effect>) -> u16 {
    EFFECT_BITS
        .iter()
        .filter(|(e, _)| effs.contains(e))
        .fold(0u16, |acc, (_, b)| acc | b)
}

#[must_use]
pub(crate) fn mask_to_effects(mask: u16) -> BTreeSet<Effect> {
    EFFECT_BITS
        .iter()
        .filter(|(_, b)| (mask & b) != 0)
        .map(|(e, _)| *e)
        .collect()
}

/// Packs a [`CapabilityPolicy`] into `plate_linker.wasm`'s `cap_flags` word.
#[must_use]
pub fn pack_cap_flags(policy: &CapabilityPolicy) -> i64 {
    i64::from(policy.has_allowlist)
        | (i64::from(effects_to_mask(&policy.allow)) << 1)
        | (i64::from(effects_to_mask(&policy.deny)) << 17)
}

/// Validates allow/deny conflicts and per-function effect masks against `policy` via `cli.wasm`.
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
    TlvReader::new(rest, "check_module_capabilities")
        .read_str_list()
        .map_err(|e| e.to_string())
}

fn push_spec_hdr9(w: &mut TlvWriter, spec: &Spec) {
    let smt = spec
        .budget
        .smt_mode
        .map_or(0, |m| (m.as_i64() << 33) | (1i64 << 35));
    let u_opt = |v: Option<usize>| v.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX));
    let u64_opt = |v: Option<u64>| v.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX));
    w.push_i64(pack_cap_flags(&spec.capabilities) | smt);
    w.push_i64(u_opt(spec.budget.max_wasm_bytes));
    w.push_i64(spec.budget.max_arena_bytes.map_or(-1, i64::from));
    w.push_i64(u64_opt(spec.budget.max_fuel));
    for v in [
        spec.budget.max_fn_params,
        spec.budget.max_fn_branches,
        spec.budget.max_loop_depth,
        spec.budget.max_fn_lines,
        spec.budget.max_file_lines,
    ] {
        w.push_i64(v.map_or(-1, i64::from));
    }
}

pub(crate) fn read_hdr9(r: &mut TlvReader<'_>) -> Result<(CapabilityPolicy, Budget), String> {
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
    Ok(r.read_str_list()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|m| VerifyFailure::new("policy", m))
        .collect())
}

/// Applies an ancestor policy ceiling onto `child` via `cli.wasm::compose_policy_chain`.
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
                    format!("compose_policy_chain failed: {e}"),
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
        merged.extend(child.bindings.iter().map(|(k, v)| (k.clone(), v.clone())));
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
        w.push_u32_str(&p.display().to_string());
        w.push_u32_bytes(&std::fs::read(p).unwrap_or_default());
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

/// Resolves effective ancestor `_plate.trn.v.md` complexity limits for a standalone `.trn` path.
#[must_use]
pub fn resolve_ancestor_complexity_limits(path: &Path) -> [i64; 5] {
    let Some(dir) = (if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    }) else {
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

/// Collects ancestor `_plate.trn.v.md` `## Bindings` (innermost first without overwriting `out`).
pub(crate) fn collect_ancestor_bindings(spec_path: &Path, out: &mut BTreeMap<String, String>) {
    let Some(dir) = spec_path.parent() else {
        return;
    };
    let files = ancestor_plate_files(dir);
    if files.is_empty() {
        return;
    }
    if let Some(res) = run_ancestor_plates_wasm(&files, None) {
        for (k, v) in res.bindings {
            out.entry(k).or_insert(v);
        }
    }
}

/// Applies all ancestor `_plate.trn.v.md` manifests above `spec_path` onto `spec`.
#[must_use]
pub fn apply_ancestor_plate_ceilings(spec_path: &Path, spec: &Spec) -> (Spec, Vec<VerifyFailure>) {
    let Some(dir) = spec_path.parent() else {
        return (spec.clone(), Vec::new());
    };
    let files = ancestor_plate_files(dir);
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
        res.bindings
            .extend(spec.bindings.iter().map(|(k, v)| (k.clone(), v.clone())));
        effective.bindings = res.bindings;
    }
    (effective, res.viols)
}

/// Resolves all `## Interface` dependencies transitively reachable from `spec`, proves behavioral
/// subtyping, and synthesizes read-only VFS overlays via `cli.wasm::resolve_interface_bindings`.
pub(crate) fn prepare_interface_overlays(
    spec: &Spec,
    consumer_src: &str,
    fs_host_root: Option<PathBuf>,
    fs_host_mounts: BTreeMap<String, PathBuf>,
    root_count: usize,
    z3: &Z3Config,
) -> Result<BTreeMap<String, Vec<u8>>, Vec<VerifyFailure>> {
    let mut w = TlvWriter::with_capacity(consumer_src.len() + 256);
    w.push_u32(root_count);
    w.push_u32_str(consumer_src);
    w.push_u32(spec.deps.len());
    for d in &spec.deps {
        w.push_u32_str(&d.plate);
    }
    w.push_u32(spec.bindings.len());
    for (iface, target) in &spec.bindings {
        w.push_u32_str(iface);
        w.push_u32_str(target);
    }
    let fs_files = [
        ("seed/sexpr_lexer.wasm", PASS_LEXER),
        ("seed/sexpr_parser.wasm", PASS_PARSER),
        ("seed/ir_checker.wasm", PASS_CHECKER),
        ("seed/spec_verify.wasm", PASS_SPEC_VERIFY),
        ("seed/smt_vcgen.wasm", PASS_VCGEN),
    ]
    .into_iter()
    .map(|(k, p)| (k.to_owned(), active_seed(p).into_owned()))
    .collect();
    let cfg = RunConfig {
        fuel_limit: 10_000_000_000,
        fs_files,
        fs_host_root,
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(CLI_VERIFY_CAP_MASK),
        smt_z3_binary: z3.binary.clone(),
        smt_use_cache: z3.use_cache,
        smt_timeout_ms: z3.timeout_ms,
        smt_offline: false,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "resolve_interface_bindings",
        &[WasmArg::Bytes(&w.into_vec())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| {
        vec![VerifyFailure::new(
            "dependencies",
            format!("resolve_interface_bindings failed: {e}"),
        )]
    })?
    .output_bytes
    .ok_or_else(|| {
        vec![VerifyFailure::new(
            "dependencies",
            "resolve_interface_bindings returned no bytes",
        )]
    })?;
    let mut r = TlvReader::new(&raw, "resolve_interface_bindings");
    let map_e = |e| vec![VerifyFailure::new("dependencies", format!("{e}"))];
    if r.read_u8().map_err(map_e)? == 0 {
        let cnt = r.read_u32().map_err(map_e)?;
        let mut overlays = BTreeMap::new();
        for _ in 0..cnt {
            overlays.insert(r.read_str().map_err(map_e)?, r.read_bytes().map_err(map_e)?);
        }
        return Ok(overlays);
    }
    let fcnt = r.read_u32().map_err(map_e)?;
    let mut failures = Vec::with_capacity(fcnt.min(64));
    for _ in 0..fcnt {
        let (stage, message, wcnt) = (
            r.read_str().map_err(map_e)?,
            r.read_str().map_err(map_e)?,
            r.read_u32().map_err(map_e)?,
        );
        let witness = (wcnt > 0).then(|| {
            let mut m = BTreeMap::new();
            for _ in 0..wcnt {
                if let (Ok(k), Ok(v)) = (r.read_str(), r.read_str()) {
                    m.insert(k, v);
                }
            }
            m
        });
        failures.push(VerifyFailure {
            stage,
            message,
            witness,
        });
    }
    Err(failures)
}
