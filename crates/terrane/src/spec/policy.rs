//! Monotonic capability/budget ceiling composition and compile-time DI (`## Interface` + `## Bindings`)
//! resolution, backed by self-hosted `cli.wasm`.

use crate::ir::{Effect, Module};
use crate::smt::Z3Config;
use crate::spec::linker::unpack_policy_and_budget;
use crate::spec::plate::PLATE_FILENAME;
use crate::spec::verify::VerifyFailure;
use crate::spec::{Budget, CapabilityPolicy, Spec};
use crate::wasm::call_cli_framed_default;
use crate::wasm::self_host_driver::{
    PASS_CHECKER, PASS_LEXER, PASS_PARSER, PASS_SPEC_VERIFY, PASS_VCGEN, active_seed,
};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, WasmArg};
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
        .fold(0u16, |a, (_, b)| a | b)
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
    let rest = call_cli_framed_default(
        "check_module_capabilities",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    )?;
    TlvReader::new(&rest, "check_module_capabilities")
        .read_str_list()
        .map_err(|e| e.to_string())
}
fn opt_i64(v: Option<u64>) -> i64 {
    v.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX))
}
fn push_spec_hdr9(w: &mut TlvWriter, spec: &Spec) {
    let b = &spec.budget;
    let smt = b.smt_mode.map_or(0, |m| (m.as_i64() << 33) | (1i64 << 35));
    w.push_i64(pack_cap_flags(&spec.capabilities) | smt);
    w.push_i64(opt_i64(b.max_wasm_bytes.map(|n| n as u64)));
    w.push_i64(b.max_arena_bytes.map_or(-1, i64::from));
    w.push_i64(opt_i64(b.max_fuel));
    for v in budget_complexity_limits(b) {
        w.push_i64(if v > 0 { v } else { -1 });
    }
}
pub(crate) fn read_complexity_limits(
    r: &mut TlvReader<'_>,
) -> Result<[Option<u32>; 5], crate::wasm::RuntimeError> {
    let mut out = [None; 5];
    for slot in &mut out {
        let v = r.read_i64()?;
        *slot = (v >= 0).then(|| u32::try_from(v).unwrap_or(u32::MAX));
    }
    Ok(out)
}
pub(crate) fn read_hdr9(
    r: &mut TlvReader<'_>,
) -> Result<(CapabilityPolicy, Budget), crate::wasm::RuntimeError> {
    let (caps, mut b) =
        unpack_policy_and_budget(r.read_i64()?, r.read_i64()?, r.read_i64()?, r.read_i64()?);
    [
        b.max_fn_params,
        b.max_fn_branches,
        b.max_loop_depth,
        b.max_fn_lines,
        b.max_file_lines,
    ] = read_complexity_limits(r)?;
    Ok((caps, b))
}
fn read_violations(r: &mut TlvReader<'_>) -> Result<Vec<VerifyFailure>, String> {
    Ok(r.read_str_list()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|m| VerifyFailure::new("policy", m))
        .collect())
}
fn merge_policy_onto(
    child: &Spec,
    caps: CapabilityPolicy,
    budget: Budget,
    mut bindings: BTreeMap<String, String>,
) -> Spec {
    let mut effective = child.clone();
    effective.capabilities = caps;
    effective.budget = budget;
    if !bindings.is_empty() {
        bindings.extend(child.bindings.iter().map(|(k, v)| (k.clone(), v.clone())));
        effective.bindings = bindings;
    }
    effective
}
/// Applies an ancestor policy ceiling onto `child` via `cli.wasm::compose_policy_chain`.
#[must_use]
pub fn apply_policy_ceiling(
    policy: &Spec,
    policy_label: &str,
    child: &Spec,
) -> (Spec, Vec<VerifyFailure>) {
    let mut w = TlvWriter::with_capacity(200);
    w.push_u32(1);
    w.push_u32_str(policy_label);
    push_spec_hdr9(&mut w, policy);
    w.push_u8(1);
    push_spec_hdr9(&mut w, child);
    let rest = match call_cli_framed_default(
        "compose_policy_chain",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    ) {
        Ok(b) => b,
        Err(msg) => return (child.clone(), vec![VerifyFailure::new("policy", msg)]),
    };
    let mut r = TlvReader::new(&rest, "compose_policy_chain");
    let Ok((caps, budget)) = read_hdr9(&mut r) else {
        return (child.clone(), Vec::new());
    };
    let viols = read_violations(&mut r).unwrap_or_default();
    (
        merge_policy_onto(child, caps, budget, policy.bindings.clone()),
        viols,
    )
}
/// Collects ancestor `_plate.trn.v.md` files from `start_dir` upward (outermost first).
#[must_use]
pub fn ancestor_plate_files(start_dir: &Path) -> Vec<PathBuf> {
    let mut chain: Vec<_> = std::iter::successors(Some(start_dir), |d| {
        d.parent().filter(|p| !p.as_os_str().is_empty())
    })
    .map(|d| d.join(PLATE_FILENAME))
    .filter(|p| p.is_file())
    .collect();
    chain.reverse();
    chain
}
type AncestorPlateResult = (
    CapabilityPolicy,
    Budget,
    Vec<VerifyFailure>,
    BTreeMap<String, String>,
);

fn load_ancestor_plates(path: &Path, child: Option<&Spec>) -> Option<AncestorPlateResult> {
    let dir = if path.is_dir() { path } else { path.parent()? };
    let files = ancestor_plate_files(dir);
    if files.is_empty() {
        return None;
    }
    let mut w = TlvWriter::with_capacity(512);
    w.push_u32(files.len());
    for p in &files {
        w.push_u32_str(&p.display().to_string());
        w.push_u32_bytes(&std::fs::read(p).unwrap_or_default());
    }
    w.push_u8(u8::from(child.is_some()));
    if let Some(c) = child {
        push_spec_hdr9(&mut w, c);
    }
    let rest = call_cli_framed_default(
        "compose_ancestor_plates",
        &[WasmArg::Bytes(&w.into_vec())],
        POLICY_FUEL,
    )
    .ok()?;
    let mut r = TlvReader::new(&rest, "compose_ancestor_plates");
    if r.read_u8().ok()? == 0 {
        return None;
    }
    let (caps, budget) = read_hdr9(&mut r).ok()?;
    Some((
        caps,
        budget,
        read_violations(&mut r).ok()?,
        r.read_str_map().ok()?,
    ))
}
/// Resolves effective ancestor `_plate.trn.v.md` complexity limits for a standalone `.trn` path.
#[must_use]
pub fn resolve_ancestor_complexity_limits(path: &Path) -> [i64; 5] {
    load_ancestor_plates(path, None).map_or([0; 5], |(_, b, _, _)| budget_complexity_limits(&b))
}
#[must_use]
pub(crate) fn budget_complexity_limits(b: &Budget) -> [i64; 5] {
    [
        b.max_fn_params,
        b.max_fn_branches,
        b.max_loop_depth,
        b.max_fn_lines,
        b.max_file_lines,
    ]
    .map(|v| i64::from(v.unwrap_or(0)))
}
/// Collects ancestor `_plate.trn.v.md` `## Bindings` (innermost first without overwriting `out`).
pub fn collect_ancestor_bindings(spec_path: &Path, out: &mut BTreeMap<String, String>) {
    if let Some((_, _, _, bindings)) = load_ancestor_plates(spec_path, None) {
        for (k, v) in bindings {
            out.entry(k).or_insert(v);
        }
    }
}
/// Applies all ancestor `_plate.trn.v.md` manifests above `spec_path` onto `spec`.
#[must_use]
pub fn apply_ancestor_plate_ceilings(spec_path: &Path, spec: &Spec) -> (Spec, Vec<VerifyFailure>) {
    load_ancestor_plates(spec_path, Some(spec)).map_or_else(
        || (spec.clone(), Vec::new()),
        |(caps, budget, viols, bindings)| (merge_policy_onto(spec, caps, budget, bindings), viols),
    )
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
    w.push_str_pairs(spec.bindings.iter());
    if spec.v02_implements_tlv.len() >= 4 {
        let b = &spec.budget;
        w.push_raw(&spec.v02_implements_tlv[..4]);
        w.push_i64(pack_cap_flags(&spec.capabilities));
        w.push_i64(opt_i64(b.max_wasm_bytes.map(|n| n as u64)));
        w.push_i64(b.max_arena_bytes.map_or(-1, i64::from));
        w.push_i64(opt_i64(b.max_fuel));
        w.push_u8(u8::from(b.smt_mode.is_some()));
        w.push_u8(
            b.smt_mode
                .map_or(0, |m| u8::try_from(m.as_i64()).unwrap_or(0)),
        );
        w.push_u32_str(&spec.name);
        let mut iw = TlvWriter::with_capacity(4 + spec.invariants_overlay_entries.len());
        if !spec.invariants.is_empty() {
            iw.push_u32(spec.invariants.len());
            iw.push_raw(&spec.invariants_overlay_entries);
        }
        w.push_u32_bytes(&iw.into_vec());
        let mut dw = TlvWriter::with_capacity(4 + spec.deps.len() * 32);
        dw.push_u32(spec.deps.len());
        for d in &spec.deps {
            dw.push_u32_str(&d.plate);
            dw.push_u8(u8::from(d.hash.is_some()));
            if let Some(h) = &d.hash {
                dw.push_u32_str(h);
            }
            dw.push_u32(
                d.allow
                    .as_ref()
                    .map_or(u32::MAX as usize, |s| usize::from(effects_to_mask(s))),
            );
        }
        w.push_u32_bytes(&dw.into_vec());
        w.push_raw(&spec.v02_implements_tlv[4..]);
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
    let mut cfg = RunConfig::for_compiler_driver(fs_files, z3, 10_000_000_000, false);
    cfg.fs_host_root = fs_host_root;
    cfg.fs_host_mounts = fs_host_mounts;
    let raw = crate::wasm::call_cli_raw(
        "resolve_interface_bindings",
        &[WasmArg::Bytes(&w.into_vec())],
        &cfg,
    )
    .map_err(|e| vec![VerifyFailure::new("dependencies", format!("{e}"))])?;
    let mut r = TlvReader::new(&raw, "resolve_interface_bindings");
    let map_e = |e| vec![VerifyFailure::new("dependencies", format!("{e}"))];
    if r.read_u8().map_err(map_e)? == 0 {
        return r.read_bytes_map(usize::MAX).map_err(map_e);
    }
    let mut failures = Vec::new();
    decode_verify_failures(&mut r, &mut failures);
    Err(failures)
}

pub(crate) fn decode_verify_failures(r: &mut TlvReader<'_>, out: &mut Vec<VerifyFailure>) {
    let fcnt = r.read_u32().unwrap_or(0);
    for _ in 0..fcnt {
        let (Ok(stage), Ok(message), Ok(wit)) = (r.read_str(), r.read_str(), r.read_str_map())
        else {
            break;
        };
        out.push(VerifyFailure {
            stage,
            message,
            witness: (!wit.is_empty()).then_some(wit),
        });
    }
}
fn call_dep_gate(
    export: &str,
    req: &[u8],
    cfg: &RunConfig,
    fallback: &str,
) -> Result<(), Vec<VerifyFailure>> {
    let raw = crate::wasm::call_cli_raw(export, &[WasmArg::Bytes(req)], cfg)
        .map_err(|e| vec![VerifyFailure::new("dependencies", format!("{e}"))])?;
    let mut r = TlvReader::new(&raw, export);
    if matches!(r.read_u8(), Ok(0)) {
        return Ok(());
    }
    let mut failures = Vec::new();
    decode_verify_failures(&mut r, &mut failures);
    if failures.is_empty() {
        failures.push(VerifyFailure::new("dependencies", fallback));
    }
    Err(failures)
}

pub(crate) fn verify_spec_imports(
    spec: &Spec,
    spec_path: Option<&Path>,
    attestations_path: Option<&Path>,
    smt_mode: crate::wasm::SmtMode,
) -> Result<(), Vec<VerifyFailure>> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cwd = std::fs::canonicalize(&cwd).unwrap_or(cwd);
    let (root, spec_rel) = spec_path.map_or((cwd.clone(), String::new()), |p| {
        let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let dir = abs.parent().unwrap_or(Path::new("."));
        let root = if abs.starts_with(&cwd) {
            cwd
        } else {
            ancestor_plate_files(dir)
                .first()
                .and_then(|f| f.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| dir.to_path_buf())
        };
        let rel = abs
            .strip_prefix(&root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        (root, rel)
    });
    let att_bytes = attestations_path
        .map(|ap| {
            std::fs::read(ap).map_err(|e| {
                vec![VerifyFailure::new(
                    "dependencies",
                    format!("failed to read --attestations '{}': {e}", ap.display()),
                )]
            })
        })
        .transpose()?;
    let mut w = TlvWriter::with_capacity(256 + att_bytes.as_ref().map_or(0, Vec::len));
    w.push_u32_str(&spec_rel);
    let ov_bits = i64::from(crate::spec::test_runner::smt_mode_ov_code(smt_mode)) << 33;
    w.push_i64(pack_cap_flags(&spec.capabilities) | ov_bits);
    w.push_u8(u8::from(att_bytes.is_some()));
    if let Some(ab) = &att_bytes {
        w.push_u32_bytes(ab);
    }
    w.push_raw(&spec.v02_imports_tlv);
    call_dep_gate(
        "verify_spec_imports",
        &w.into_vec(),
        &RunConfig::with_fs_root(root, true, 500_000_000),
        "import verification failed",
    )
}

pub(crate) fn verify_sequence_participants(
    spec: &Spec,
    module_name: &str,
    spec_path: Option<&Path>,
    search_roots: &[PathBuf],
) -> Result<(), Vec<VerifyFailure>> {
    let (mut mounts, mut prefixes, mut seen) = (BTreeMap::new(), Vec::new(), BTreeSet::new());
    let mut add = |p: &Path| {
        let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if c.is_dir() && seen.insert(c.clone()) {
            let k = format!("r{}", prefixes.len());
            mounts.insert(k.clone(), c);
            prefixes.push(k);
        }
    };
    if let Some(sp) = spec_path.and_then(Path::parent) {
        add(if sp.as_os_str().is_empty() {
            Path::new(".")
        } else {
            sp
        });
    }
    for r in search_roots {
        add(r);
    }
    if let Ok(cwd) = std::env::current_dir() {
        add(&cwd);
    }
    let stem = spec_path
        .and_then(|p| p.file_name().and_then(|s| s.to_str()))
        .map_or("", |s| {
            s.strip_suffix(".trn.v.md")
                .or_else(|| s.strip_suffix(".v.md"))
                .unwrap_or(s)
        });
    let mut w = TlvWriter::with_capacity(128 + spec.v03_seq_meta_tlv.len());
    for s in [spec.name.as_str(), module_name, stem] {
        w.push_u32_str(s);
    }
    w.push_str_list(&prefixes);
    w.push_raw(&spec.v03_seq_meta_tlv);
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_host_mounts: mounts,
        fs_read_only: true,
        ..RunConfig::default()
    };
    call_dep_gate(
        "verify_sequence_participants",
        &w.into_vec(),
        &cfg,
        "sequence participant verification failed",
    )
}
