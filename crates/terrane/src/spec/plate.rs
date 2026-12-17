//! Terrane **Plates** — capability-bounded packages and recursive meta-package bundles
//! (`_plate.trn.v.md`) with deterministic BLAKE3 Merkle roots.
//!
//! Plate discovery, recursive `## Includes` cycle detection, ancestor `_plate.trn.v.md`
//! policy ceiling composition, capability enforcement, executable `## Entrypoint` resolution,
//! and canonical `terrane-plate-v1` BLAKE3 Merkle hashing are all executed inside Terrane's
//! self-hosted `plates/cli/.trn/bootstrap/cli.wasm` (`cli/plate/resolver`, bridged by
//! [`crate::spec::plate_plan`]).

use crate::ir::Module;
use crate::spec::ast::{Budget, CapabilityPolicy, Spec, SpecParseError};
use crate::spec::markdown::{is_valid_namespace, md_err};
use crate::spec::parse_spec;
use crate::spec::plate_plan::inspect_plate;
use crate::spec::policy::mask_to_effects;
use crate::wasm::{parse_markdown_spec_self_hosted, parse_module};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Convention filename for a plate or meta-plate manifest inside a plate directory.
pub const PLATE_FILENAME: &str = "_plate.trn.v.md";

/// Hidden subdirectory inside each standalone plate holding its verified `.trn` implementations.
pub const TRN_DIR_NAME: &str = ".trn";

/// Convention filename for an executable plate's default entrypoint specification.
pub const MAIN_SPEC_FILENAME: &str = "main.trn.v.md";

/// Convention function name exported by `main.trn.v.md` (or when `## Entrypoint` omits `::<fn>`).
pub const MAIN_FUNCTION_NAME: &str = "main";

/// Declared or convention entrypoint for an executable Plate (`<module>::<function>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateEntrypoint {
    /// Canonical module namespace inside the Plate (e.g. `greeter/main`).
    pub module: String,
    /// Exported function name to invoke (e.g. `main`).
    pub function: String,
}

impl std::fmt::Display for PlateEntrypoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}::{}", self.module, self.function)
    }
}

/// Resolves the companion `.trn` implementation path for a `.trn.v.md` spec file.
///
/// Prefers `<dir>/.trn/<name>.trn`, then multi-file private `<dir>/.trn/<name>/` directory,
/// falling back to sibling `<dir>/<name>.trn`.
#[must_use]
pub fn resolve_spec_module_path(spec_path: &Path) -> PathBuf {
    let Some(stem) = spec_path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".trn.v.md"))
    else {
        return spec_path.to_path_buf();
    };
    let dir = spec_path.parent().unwrap_or_else(|| Path::new(""));
    let trn_name = format!("{stem}.trn");
    let primary = dir.join(TRN_DIR_NAME).join(&trn_name);
    if primary.is_file() {
        return primary;
    }
    let dir_cand = dir.join(TRN_DIR_NAME).join(stem);
    if dir_cand.is_dir() {
        return dir_cand;
    }
    let sibling = dir.join(&trn_name);
    if sibling.is_file() { sibling } else { primary }
}

pub(crate) fn dir_trn_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut parts: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("trn"))
        .collect();
    parts.sort();
    Ok(parts)
}

/// Loads a Terrane module source from either a single `.trn` file or a multi-file private
/// `.trn/<name>/` directory (merging sorted `*.trn` fragments via `cli.wasm::merge_module_parts`).
pub fn read_module_source(path: &Path) -> Result<String, String> {
    if path.is_file() {
        if path.extension().and_then(|e| e.to_str()) == Some("trn") {
            let dir_sib = path.with_extension("");
            if dir_sib.is_dir() && !dir_trn_files(&dir_sib)?.is_empty() {
                return Err(format!(
                    "ambiguous module implementation: both '{}' and '{}' exist",
                    path.display(),
                    dir_sib.display()
                ));
            }
        }
        return fs::read_to_string(path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("failed to read '{}': not found", path.display()));
    }
    let parts = dir_trn_files(path)?;
    if parts.is_empty() {
        return Err(format!(
            "multi-file module directory '{}' contains no .trn files",
            path.display()
        ));
    }
    let mut w = crate::wasm::tlv::TlvWriter::with_capacity(4096);
    w.push_u32(parts.len());
    for p in &parts {
        let src =
            fs::read_to_string(p).map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
        w.push_u32_str(&p.display().to_string());
        w.push_u32_str(&src);
    }
    let req = w.into_vec();
    let raw = crate::wasm::call_cli_bytes(
        "merge_module_parts",
        &[crate::wasm::WasmArg::Bytes(&req)],
        50_000_000,
    )
    .map_err(|e| format!("merge_module_parts failed: {e}"))?;
    let (&status, body) = raw
        .split_first()
        .ok_or_else(|| "merge_module_parts returned empty output".to_owned())?;
    let text = String::from_utf8(body.to_vec())
        .map_err(|e| format!("merge_module_parts returned non-UTF-8: {e}"))?;
    if status == 0 { Ok(text) } else { Err(text) }
}

/// Parsed `_plate.trn.v.md` manifest declaring a plate's capability ceiling and bundled sub-plates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateManifest {
    /// Plate namespace (e.g. `std`, `std/core`, `std/alloc`).
    pub name: String,
    /// Capability ceiling enforced across all member modules in this plate.
    pub capabilities: CapabilityPolicy,
    /// Optional resource budget ceiling for member modules.
    pub budget: Budget,
    /// Sub-plates bundled into this plate (meta-plate aggregation).
    pub includes: Vec<String>,
    /// Optional explicit `## Entrypoint` marking this plate as executable.
    pub entrypoint: Option<PlateEntrypoint>,
    /// Compile-time DI interface bindings declared under `## Bindings`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, String>,
}

/// A single verified module member inside a resolved plate.
#[derive(Debug, Clone)]
pub struct PlateMember {
    /// Canonical module namespace (e.g. `std/core/hash`).
    pub namespace: String,
    /// Spec file path.
    pub spec_path: PathBuf,
    /// Source `.trn` module path.
    pub module_path: PathBuf,
    /// Parsed human boundary spec (with ancestor policies applied).
    pub spec: Spec,
    /// Parsed Terrane IR module.
    pub module: Module,
    /// BLAKE3 hex hash of canonical spec text.
    pub spec_hash: String,
    /// BLAKE3 hex hash of canonical formatted IR module.
    pub module_hash: String,
}

/// A fully resolved plate (including any transitively bundled sub-plates) and its Merkle root.
#[derive(Debug, Clone)]
pub struct ResolvedPlate {
    /// Plate namespace.
    pub name: String,
    /// Root filesystem directory of this plate.
    pub plate_dir: PathBuf,
    /// Optional explicit `_plate.trn.v.md` manifest path.
    pub manifest_path: Option<PathBuf>,
    /// Effective capability ceiling of the plate.
    pub capabilities: CapabilityPolicy,
    /// Optional resource budget ceiling declared in `_plate.trn.v.md`.
    pub budget: Budget,
    /// Direct sub-plates bundled by this plate.
    pub includes: Vec<String>,
    /// Resolved executable entrypoint (explicit `## Entrypoint` or convention `main.trn.v.md::main`).
    pub entrypoint: Option<PlateEntrypoint>,
    /// All leaf modules transitively belonging to this plate, keyed by module namespace.
    pub members: BTreeMap<String, PlateMember>,
    /// Deterministic BLAKE3 Merkle hash over sorted `(namespace, spec_hash, module_hash)`.
    pub merkle_hash: String,
}

/// Compact serializable summary of a resolved plate (for CLI / JSON / reports).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateSummary {
    /// Plate namespace.
    pub name: String,
    /// BLAKE3 Merkle root digest (64 hex chars).
    pub merkle_hash: String,
    /// Direct bundled sub-plates (empty for leaf plates).
    pub includes: Vec<String>,
    /// Optional executable entrypoint (`<module>::<function>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entrypoint: Option<String>,
    /// Member module namespaces in deterministic order.
    pub members: Vec<String>,
    /// Effective allowed capabilities (`None` if unconstrained).
    pub allowed_effects: Option<Vec<String>>,
}

pub(crate) fn allowed_effects_summary(policy: &CapabilityPolicy) -> Option<Vec<String>> {
    policy
        .has_allowlist
        .then(|| policy.allow.iter().map(ToString::to_string).collect())
}

impl ResolvedPlate {
    /// Builds a compact JSON-friendly summary of this resolved plate.
    #[must_use]
    pub fn summary(&self) -> PlateSummary {
        PlateSummary {
            name: self.name.clone(),
            merkle_hash: self.merkle_hash.clone(),
            includes: self.includes.clone(),
            entrypoint: self.entrypoint.as_ref().map(ToString::to_string),
            members: self.members.keys().cloned().collect(),
            allowed_effects: allowed_effects_summary(&self.capabilities),
        }
    }
}

/// Parses a `_plate.trn.v.md` manifest file using Terrane's self-hosted `spec_parser.wasm`.
pub fn parse_plate_manifest(input: &str) -> Result<PlateManifest, SpecParseError> {
    let parsed = parse_markdown_spec_self_hosted(input)
        .map_err(|e| md_err(1, format!("self-hosted spec_parser.wasm failed: {e}")))?
        .map_err(|e| md_err(e.line.max(1), format!("plate manifest: {}", e.describe())))?;
    if !is_valid_namespace(&parsed.name) {
        return Err(md_err(
            1,
            format!("invalid plate namespace '{}'", parsed.name),
        ));
    }
    let mut includes = Vec::new();
    let mut seen_includes = BTreeSet::new();
    for sub in parsed.includes {
        if !is_valid_namespace(&sub) {
            return Err(md_err(
                1,
                format!("invalid included sub-plate namespace '{sub}'"),
            ));
        }
        if seen_includes.insert(sub.clone()) {
            includes.push(sub);
        }
    }
    let mut bindings = BTreeMap::new();
    for b in &parsed.bindings {
        if !is_valid_namespace(&b.iface) || !is_valid_namespace(&b.target) {
            return Err(md_err(
                b.line,
                format!("invalid binding '{}' = '{}'", b.iface, b.target),
            ));
        }
        if bindings.insert(b.iface.clone(), b.target.clone()).is_some() {
            return Err(md_err(
                b.line,
                format!("duplicate binding for interface '{}'", b.iface),
            ));
        }
    }
    let mut comp = [None; 5];
    for rec in parsed.raw_words.get(16..).unwrap_or(&[]).as_chunks::<6>().0 {
        if rec[0] == 40 {
            for (dst, &val) in comp.iter_mut().zip(&rec[1..6]) {
                *dst = u32::try_from(val).ok();
            }
            break;
        }
    }
    Ok(PlateManifest {
        name: parsed.name,
        capabilities: CapabilityPolicy {
            has_allowlist: parsed.has_allowlist,
            allow: mask_to_effects(parsed.allow_mask),
            deny: mask_to_effects(parsed.deny_mask),
        },
        budget: Budget {
            max_wasm_bytes: parsed.max_wasm_bytes,
            max_arena_bytes: parsed.max_arena_bytes,
            max_fuel: parsed.max_fuel,
            smt_mode: parsed.smt_mode_explicit.then_some(parsed.smt_mode),
            max_fn_params: comp[0],
            max_fn_branches: comp[1],
            max_loop_depth: comp[2],
            max_fn_lines: comp[3],
            max_file_lines: comp[4],
        },
        includes,
        entrypoint: parsed.entrypoint.map(|e| PlateEntrypoint {
            module: e.module,
            function: e.function,
        }),
        bindings,
    })
}

/// Searches `search_roots` to locate and resolve `plate_name`.
///
/// Each root may be a multi-plate directory (containing `<root>/<plate_name>/`) or a
/// standalone single-plate root directory whose `_plate.trn.v.md` declares `# <plate_name>`.
pub fn discover_plate(plate_name: &str, search_roots: &[PathBuf]) -> Result<ResolvedPlate, String> {
    if !is_valid_namespace(plate_name) {
        return Err(format!("invalid plate namespace '{plate_name}'"));
    }
    for root in search_roots {
        if root.join(plate_name).is_dir() || is_matching_root_plate(root, plate_name) {
            return load_plate(plate_name, root);
        }
    }
    Err(format!(
        "plate '{plate_name}' not found in any configured search root"
    ))
}

fn is_matching_root_plate(root: &Path, plate_name: &str) -> bool {
    let manifest = root.join(PLATE_FILENAME);
    let Ok(raw) = fs::read_to_string(&manifest) else {
        return false;
    };
    parse_plate_manifest(&raw).is_ok_and(|m| m.name == plate_name)
}

/// Resolves a standalone plate (and any recursively included sub-plates) under `plates_root`.
pub fn load_plate(plate_name: &str, plates_root: &Path) -> Result<ResolvedPlate, String> {
    let plan = inspect_plate(plate_name, plates_root)?;
    let plate_dir = if plan.is_root {
        plates_root.to_path_buf()
    } else {
        plates_root.join(plate_name)
    };
    let manifest_path = plan.has_manifest.then(|| plate_dir.join(PLATE_FILENAME));
    let mut members = BTreeMap::new();
    for m in plan.members {
        let spec_path = plates_root.join(&m.spec_rel);
        let module_path = plates_root.join(&m.module_rel);
        let spec_raw = fs::read_to_string(&spec_path)
            .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
        let mut spec = parse_spec(&spec_raw)
            .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;
        spec.capabilities = m.capabilities;
        spec.budget = m.budget;
        crate::spec::bindings::collect_ancestor_bindings(&spec_path, &mut spec.bindings);
        let mod_raw = read_module_source(&module_path)?;
        let module = parse_module(&mod_raw)
            .map_err(|e| format!("failed to parse '{}': {e}", module_path.display()))?;
        members.insert(
            m.namespace.clone(),
            PlateMember {
                namespace: m.namespace,
                spec_path,
                module_path,
                spec,
                module,
                spec_hash: m.spec_hash,
                module_hash: m.module_hash,
            },
        );
    }
    Ok(ResolvedPlate {
        name: plan.name,
        plate_dir,
        manifest_path,
        capabilities: plan.capabilities,
        budget: plan.budget,
        includes: plan.includes,
        entrypoint: plan.entrypoint,
        members,
        merkle_hash: plan.merkle_hash,
    })
}
