//! Capability-attenuated cross-plate linker, tree-shaker, and Plate plan resolver,
//! backed by Terrane's self-hosted `plates/cli/.trn/bootstrap/cli.wasm` (`cli/plate/{linker,resolver}`).

use crate::ir::{Module, format_module};
use crate::smt::Z3Config;
use crate::spec::ast::{Budget, CapabilityPolicy, Spec};
use crate::spec::plate::{PlateEntrypoint, PlateSummary, allowed_effects_summary};
use crate::spec::policy::{effects_to_mask, mask_to_effects, prepare_interface_overlays};
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, RuntimeError, SmtMode, WasmArg, call_cli_framed,
    parse_module, run_wasm_args,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Lightweight per-member metadata returned by self-hosted `cli.wasm::resolve_plate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateMemberMetadata {
    /// Canonical module namespace.
    pub namespace: String,
    /// Relative `.trn.v.md` spec path under `plates_root`.
    pub spec_rel: String,
    /// Relative `.trn` module path under `plates_root`.
    pub module_rel: String,
    /// BLAKE3 hex hash of spec bytes.
    pub spec_hash: String,
    /// BLAKE3 hex hash of canonical IR bytes.
    pub module_hash: String,
    /// Number of functions declared in the module.
    pub fn_count: usize,
    /// Effective composed capability policy.
    pub capabilities: CapabilityPolicy,
    /// Effective composed budget ceiling.
    pub budget: Budget,
}

/// Lightweight resolved Plate plan returned directly by `cli.wasm::resolve_plate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPlatePlan {
    /// Plate namespace.
    pub name: String,
    /// Whether this plate lives directly at `plates_root` (standalone root plate).
    pub is_root: bool,
    /// Whether `_plate.trn.v.md` exists.
    pub has_manifest: bool,
    /// Effective capability ceiling of the plate.
    pub capabilities: CapabilityPolicy,
    /// Optional resource budget ceiling declared in `_plate.trn.v.md`.
    pub budget: Budget,
    /// Direct sub-plates bundled by this plate.
    pub includes: Vec<String>,
    /// Resolved executable entrypoint.
    pub entrypoint: Option<PlateEntrypoint>,
    /// Sorted member metadata.
    pub members: Vec<PlateMemberMetadata>,
    /// Deterministic `terrane-plate-v1` BLAKE3 Merkle hash.
    pub merkle_hash: String,
}

impl ResolvedPlatePlan {
    /// Returns the filesystem directory containing this Plate under `plates_root`.
    #[must_use]
    pub fn plate_dir(&self, plates_root: &Path) -> PathBuf {
        if self.is_root {
            plates_root.to_path_buf()
        } else {
            plates_root.join(&self.name)
        }
    }

    /// Builds a compact JSON-friendly [`PlateSummary`] directly from the self-hosted plan.
    #[must_use]
    pub fn summary(&self) -> PlateSummary {
        PlateSummary {
            name: self.name.clone(),
            merkle_hash: self.merkle_hash.clone(),
            includes: self.includes.clone(),
            entrypoint: self.entrypoint.as_ref().map(ToString::to_string),
            members: self.members.iter().map(|m| m.namespace.clone()).collect(),
            allowed_effects: allowed_effects_summary(&self.capabilities),
        }
    }
}

/// Resolves a Plate directly via `cli.wasm::resolve_plate` under a read-only filesystem root.
pub fn inspect_plate(plate_name: &str, plates_root: &Path) -> Result<ResolvedPlatePlan, String> {
    if plate_name.len() > 256 {
        return Err(format!("invalid plate namespace '{plate_name}'"));
    }
    let mut cfg = RunConfig::with_fs_root(plates_root.to_path_buf(), true, 2_000_000_000);
    cfg.fs_max_file_bytes = 4 * 1024 * 1024;
    let payload = call_cli_framed(
        "resolve_plate",
        &[WasmArg::Bytes(plate_name.as_bytes())],
        &cfg,
    )?;
    decode_plate_plan(&payload).map_err(|e| e.to_string())
}

fn decode_plate_plan(payload: &[u8]) -> Result<ResolvedPlatePlan, RuntimeError> {
    let mut r = TlvReader::new(payload, "resolve_plate");
    let (name, is_root, has_manifest) = (r.read_str()?, r.read_u8()? != 0, r.read_u8()? != 0);
    let (capabilities, budget) =
        unpack_policy_and_budget(r.read_i64()?, r.read_i64()?, r.read_i64()?, r.read_i64()?);
    let merkle_hash = r.read_str()?;
    let entrypoint = (r.read_u8()? != 0)
        .then(|| {
            Ok::<_, RuntimeError>(PlateEntrypoint {
                module: r.read_str()?,
                function: r.read_str()?,
            })
        })
        .transpose()?;
    let includes = r.read_str_list()?;
    let mem_cnt = r.read_u32()?;
    let mut members = Vec::with_capacity(mem_cnt);
    for _ in 0..mem_cnt {
        let (namespace, spec_rel, module_rel, spec_hash, module_hash, fn_count) = (
            r.read_str()?,
            r.read_str()?,
            r.read_str()?,
            r.read_str()?,
            r.read_str()?,
            r.read_u32()?,
        );
        let (capabilities, budget) =
            unpack_policy_and_budget(r.read_i64()?, r.read_i64()?, r.read_i64()?, r.read_i64()?);
        members.push(PlateMemberMetadata {
            namespace,
            spec_rel,
            module_rel,
            spec_hash,
            module_hash,
            fn_count,
            capabilities,
            budget,
        });
    }
    Ok(ResolvedPlatePlan {
        name,
        is_root,
        has_manifest,
        capabilities,
        budget,
        includes,
        entrypoint,
        members,
        merkle_hash,
    })
}

pub(crate) fn unpack_policy_and_budget(
    cap_flags: i64,
    max_wasm: i64,
    max_arena: i64,
    max_fuel: i64,
) -> (CapabilityPolicy, Budget) {
    let bits = u64::from_ne_bytes(cap_flags.to_ne_bytes());
    let capabilities = CapabilityPolicy {
        has_allowlist: (bits & 1) != 0,
        allow: mask_to_effects(((bits >> 1) & 0xFFFF) as u16),
        deny: mask_to_effects(((bits >> 17) & 0xFFFF) as u16),
    };
    let budget = Budget {
        max_wasm_bytes: usize::try_from(max_wasm).ok(),
        max_arena_bytes: u32::try_from(max_arena).ok(),
        max_fuel: u64::try_from(max_fuel).ok(),
        smt_mode: (((bits >> 35) & 1) != 0).then(|| SmtMode::from_bits(bits >> 33)),
        ..Budget::default()
    };
    (capabilities, budget)
}

/// Output of linking a consumer module against its declared plate dependencies.
#[derive(Debug, Clone)]
pub struct LinkedProgram {
    /// Linked, tree-shaken `Module` ready for checking, modular Z3 proof, and Wasm emission.
    pub module: Module,
    /// Names of the consumer's own (local) functions.
    pub local_functions: BTreeSet<String>,
    /// Qualified names of imported dependency functions pulled in by tree-shaking.
    pub imported_functions: Vec<String>,
    /// Summaries (including BLAKE3 Merkle roots) of all resolved direct plates.
    pub resolved_plates: Vec<PlateSummary>,
    /// Mangled struct invariants `(Dep_<ns>__<Struct>, lowered_sexpr)` inherited from linked dependencies.
    pub inherited_invariants: Vec<(String, String)>,
}

/// Resolves all plates declared in `spec.deps`, enforces BLAKE3 pins, interface `## Bindings`,
/// and capability attenuation, and tree-shakes reachable dependency items via `cli.wasm::link_module`.
pub fn resolve_and_link(
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    resolve_and_link_with_z3(spec, module, search_roots, &Z3Config::default())
}

/// Same as [`resolve_and_link`], using an explicit [`Z3Config`] for behavioral subtyping proofs.
pub fn resolve_and_link_with_z3(
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
    z3: &Z3Config,
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    let local_functions: BTreeSet<String> =
        module.functions.iter().map(|f| f.name.clone()).collect();
    if spec.deps.is_empty() && spec.bindings.is_empty() {
        return Ok(LinkedProgram {
            module: module.clone(),
            local_functions,
            imported_functions: Vec::new(),
            resolved_plates: Vec::new(),
            inherited_invariants: Vec::new(),
        });
    }
    let mod_src = format_module(module);
    let (fs_host_root, fs_host_mounts, root_count) = prepare_search_mounts(search_roots);
    let overlays = prepare_interface_overlays(
        spec,
        &mod_src,
        fs_host_root.clone(),
        fs_host_mounts.clone(),
        root_count,
        z3,
    )?;
    if spec.deps.is_empty() {
        return Ok(LinkedProgram {
            module: module.clone(),
            local_functions,
            imported_functions: Vec::new(),
            resolved_plates: Vec::new(),
            inherited_invariants: Vec::new(),
        });
    }
    let mut w = TlvWriter::with_capacity(mod_src.len() + 256);
    w.push_u32(root_count);
    w.push_u32_str(&mod_src);
    w.push_u32(spec.deps.len());
    for dep in &spec.deps {
        w.push_u32_str(&dep.plate);
        w.push_u32_str(dep.hash.as_deref().unwrap_or(""));
        w.push_i64(
            dep.allow
                .as_ref()
                .map_or(-1i64, |set| i64::from(effects_to_mask(set))),
        );
    }
    let cfg = RunConfig {
        fuel_limit: 10_000_000_000,
        fs_files: overlays,
        fs_host_root,
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 4 * 1024 * 1024,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "link_module",
        &[WasmArg::Bytes(&w.into_vec())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| {
        vec![dep_fail(format!(
            "self-hosted cli.wasm::link_module failed: {e}"
        ))]
    })?
    .output_bytes
    .ok_or_else(|| {
        vec![dep_fail(
            "cli.wasm::link_module returned no bytes".to_owned(),
        )]
    })?;
    decode_link_response(&raw, local_functions)
}

fn prepare_search_mounts(
    search_roots: &[PathBuf],
) -> (Option<PathBuf>, BTreeMap<String, PathBuf>, usize) {
    let mut unique = Vec::new();
    for root in search_roots {
        if let Ok(canon) = fs::canonicalize(root)
            && !unique.contains(&canon)
        {
            unique.push(canon);
        }
    }
    match unique.as_slice() {
        [] => (None, BTreeMap::new(), 0),
        [single] => (Some(single.clone()), BTreeMap::new(), 0),
        many => {
            let mounts = many
                .iter()
                .enumerate()
                .map(|(i, d)| (format!("r{i}"), d.clone()))
                .collect();
            (None, mounts, many.len())
        }
    }
}

type LinkPayload = (
    String,
    Vec<String>,
    Vec<PlateSummary>,
    Vec<(String, String)>,
);

fn decode_link_inner(raw: &[u8]) -> Result<Result<LinkPayload, Vec<String>>, RuntimeError> {
    let mut r = TlvReader::new(raw, "cli.wasm::link_module");
    if r.read_u8()? != 0 {
        return Ok(Err(r.read_str_list()?));
    }
    let (linked_src, imported_functions, plate_cnt) =
        (r.read_str()?, r.read_str_list()?, r.read_u32()?);
    let mut resolved_plates = Vec::with_capacity(plate_cnt);
    for _ in 0..plate_cnt {
        let (name, merkle_hash, has_allowlist) = (r.read_str()?, r.read_str()?, r.read_u8()? != 0);
        let allow_mask = u16::try_from(r.read_u32()? & 0xFFFF).unwrap_or(0);
        let allowed_effects = has_allowlist.then(|| {
            mask_to_effects(allow_mask)
                .into_iter()
                .map(|e| e.to_string())
                .collect()
        });
        let (entrypoint, includes, members) =
            (r.read_opt_str()?, r.read_str_list()?, r.read_str_list()?);
        resolved_plates.push(PlateSummary {
            name,
            merkle_hash,
            includes,
            entrypoint,
            members,
            allowed_effects,
        });
    }
    let mut inherited_invariants = Vec::new();
    if r.remaining() >= 4 {
        let inv_cnt = r.read_u32()?;
        inherited_invariants.reserve(inv_cnt);
        for _ in 0..inv_cnt {
            inherited_invariants.push((r.read_u16_str()?, r.read_str()?));
        }
    }
    Ok(Ok((
        linked_src,
        imported_functions,
        resolved_plates,
        inherited_invariants,
    )))
}

fn decode_link_response(
    raw: &[u8],
    local_functions: BTreeSet<String>,
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    let (linked_src, imported_functions, resolved_plates, inherited_invariants) =
        match decode_link_inner(raw).map_err(|e| vec![dep_fail(e.to_string())])? {
            Ok(v) => v,
            Err(msgs) => return Err(msgs.into_iter().map(dep_fail).collect()),
        };
    let module = parse_module(&linked_src)
        .map_err(|e| vec![dep_fail(format!("failed to parse linked module: {e}"))])?;
    Ok(LinkedProgram {
        module,
        local_functions,
        imported_functions,
        resolved_plates,
        inherited_invariants,
    })
}

fn dep_fail(message: String) -> VerifyFailure {
    VerifyFailure::new("dependencies", message)
}

/// Reads a `.trn` module file and links any sibling spec's `## Dependencies` into formatted IR.
pub fn resolve_linked_trn_source(trn_path: &Path) -> Result<String, String> {
    let raw = crate::spec::read_module_source(trn_path)?;
    let (Some(trn_dir), Some(stem)) = (
        trn_path.parent(),
        trn_path.file_stem().and_then(|s| s.to_str()),
    ) else {
        return Ok(raw);
    };
    if trn_dir.file_name().and_then(|n| n.to_str()) != Some(crate::spec::TRN_DIR_NAME) {
        return Ok(raw);
    }
    let Some(spec_path) = trn_dir.parent().map(|d| d.join(format!("{stem}.trn.v.md"))) else {
        return Ok(raw);
    };
    if !spec_path.is_file() {
        return Ok(raw);
    }
    let spec_src = fs::read_to_string(&spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut spec = crate::spec::parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;
    crate::spec::policy::collect_ancestor_bindings(&spec_path, &mut spec.bindings);
    if spec.deps.is_empty() {
        return Ok(raw);
    }
    let mut roots = crate::spec::test_runner::infer_plate_search_roots(&spec_path, &[]);
    if roots.is_empty() {
        roots.push(PathBuf::from("plates"));
    }
    let module =
        parse_module(&raw).map_err(|e| format!("failed to parse '{}': {e}", trn_path.display()))?;
    let linked = resolve_and_link(&spec, &module, &roots).map_err(|fails| {
        let msgs: Vec<String> = fails.into_iter().map(|f| f.message).collect();
        format!(
            "dependency linking failed for '{}': {}",
            trn_path.display(),
            msgs.join("; ")
        )
    })?;
    Ok(format_module(&linked.module))
}
