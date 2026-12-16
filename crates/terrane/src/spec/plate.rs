//! Terrane **Plates** — capability-bounded packages and recursive meta-package bundles
//! (`_plate.trn.md`) with deterministic BLAKE3 Merkle roots.
//!
//! A *plate* can hold `.trn` modules directly (e.g. `std/core`), bundle sub-plates via
//! `## Includes` (e.g. `std` bundling `std/core` + `std/alloc`), or both.

use crate::ir::{Module, format_module};
use crate::spec::ast::{Budget, CapabilityPolicy, Spec};
use crate::spec::markdown::is_valid_namespace;
use crate::spec::markdown_helpers::md_err;
use crate::spec::parse_spec;
use crate::spec::parser::SpecParseError;
use crate::spec::plate_discover::resolve_plate_entrypoint;
use crate::spec::policy::{apply_policy_ceiling, effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::wasm::{check_module_caps_self_hosted, parse_markdown_spec_self_hosted, parse_module};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Convention filename for a plate or meta-plate manifest inside a plate directory.
pub const PLATE_FILENAME: &str = "_plate.trn.md";

/// Hidden subdirectory inside each standalone plate holding its verified `.trn` implementations.
pub const TRN_DIR_NAME: &str = ".trn";

/// Convention filename for an executable plate's default entrypoint specification.
pub const MAIN_SPEC_FILENAME: &str = "main.trn.md";

/// Convention function name exported by `main.trn.md` (or when `## Entrypoint` omits `::<fn>`).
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

/// Resolves the companion `.trn` implementation path for a `.trn.md` spec file.
///
/// Prefers the standalone-plate convention `<dir>/.trn/<name>.trn`, falling back to a sibling
/// `<dir>/<name>.trn` only if the sibling exists and the `.trn/` file does not.
#[must_use]
pub fn resolve_spec_module_path(spec_path: &Path) -> PathBuf {
    let dir = spec_path.parent().unwrap_or_else(|| Path::new(""));
    let stem = spec_path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".trn.md"))
        .unwrap_or("module");
    let trn_name = format!("{stem}.trn");
    let primary = dir.join(TRN_DIR_NAME).join(&trn_name);
    if primary.is_file() {
        return primary;
    }
    let sibling = dir.join(&trn_name);
    if sibling.is_file() {
        return sibling;
    }
    primary
}

/// Parsed `_plate.trn.md` manifest declaring a plate's capability ceiling and bundled sub-plates.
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
    /// Optional explicit `_plate.trn.md` manifest path.
    pub manifest_path: Option<PathBuf>,
    /// Effective capability ceiling of the plate.
    pub capabilities: CapabilityPolicy,
    /// Optional resource budget ceiling declared in `_plate.trn.md`.
    pub budget: Budget,
    /// Direct sub-plates bundled by this plate.
    pub includes: Vec<String>,
    /// Resolved executable entrypoint (explicit `## Entrypoint` or convention `main.trn.md::main`).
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

impl ResolvedPlate {
    /// Builds a compact JSON-friendly summary of this resolved plate.
    #[must_use]
    pub fn summary(&self) -> PlateSummary {
        let allowed_effects = if self.capabilities.has_allowlist {
            Some(
                self.capabilities
                    .allow
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            )
        } else {
            None
        };
        PlateSummary {
            name: self.name.clone(),
            merkle_hash: self.merkle_hash.clone(),
            includes: self.includes.clone(),
            entrypoint: self.entrypoint.as_ref().map(ToString::to_string),
            members: self.members.keys().cloned().collect(),
            allowed_effects,
        }
    }
}

/// Parses a `_plate.trn.md` manifest file using Terrane's self-hosted `spec_parser.wasm`.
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
        },
        includes,
        entrypoint: parsed.entrypoint.map(|e| PlateEntrypoint {
            module: e.module,
            function: e.function,
        }),
    })
}

/// Searches `search_roots` to locate and resolve `plate_name`.
///
/// Each root may be a multi-plate directory (containing `<root>/<plate_name>/`) or a
/// standalone single-plate root directory whose `_plate.trn.md` declares `# <plate_name>`.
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
    let mut visiting = BTreeSet::new();
    load_plate_inner(plate_name, plates_root, &mut visiting)
}

fn load_plate_inner(
    plate_name: &str,
    plates_root: &Path,
    visiting: &mut BTreeSet<String>,
) -> Result<ResolvedPlate, String> {
    if !visiting.insert(plate_name.to_owned()) {
        return Err(format!(
            "cyclic plate include detected involving '{plate_name}'"
        ));
    }

    let plate_dir = if plates_root.join(plate_name).is_dir() {
        plates_root.join(plate_name)
    } else if is_matching_root_plate(plates_root, plate_name) {
        plates_root.to_path_buf()
    } else {
        visiting.remove(plate_name);
        return Err(format!(
            "plate '{plate_name}' directory '{}' does not exist",
            plates_root.join(plate_name).display()
        ));
    };

    let manifest_file = plate_dir.join(PLATE_FILENAME);
    let (manifest_path, capabilities, budget, includes, manifest_entrypoint) =
        if manifest_file.is_file() {
            let raw = fs::read_to_string(&manifest_file)
                .map_err(|e| format!("failed to read '{}': {e}", manifest_file.display()))?;
            let manifest = parse_plate_manifest(&raw)
                .map_err(|e| format!("failed to parse '{}': {e}", manifest_file.display()))?;
            if manifest.name != plate_name {
                visiting.remove(plate_name);
                return Err(format!(
                    "plate manifest '{}' declares '# {}' but lives at '{plate_name}'",
                    manifest_file.display(),
                    manifest.name
                ));
            }
            (
                Some(manifest_file),
                manifest.capabilities,
                manifest.budget,
                manifest.includes,
                manifest.entrypoint,
            )
        } else {
            (
                None,
                CapabilityPolicy::default(),
                Budget::default(),
                Vec::new(),
                None,
            )
        };

    let mut members: BTreeMap<String, PlateMember> = BTreeMap::new();

    // 1. Recursively include any bundled sub-plates declared in `## Includes`.
    for sub_name in &includes {
        let sub = load_plate_inner(sub_name, plates_root, visiting)?;
        for (ns, member) in sub.members {
            enforce_plate_ceiling(plate_name, &capabilities, &member)?;
            members.insert(ns, member);
        }
    }

    // 2. Load any direct `.trn.md` modules inside this plate directory.
    let direct_specs = collect_plate_specs(&plate_dir, includes.is_empty())?;
    for spec_path in direct_specs {
        let member = load_plate_member(plates_root, &spec_path)?;
        enforce_plate_ceiling(plate_name, &capabilities, &member)?;
        members.insert(member.namespace.clone(), member);
    }

    visiting.remove(plate_name);
    if members.is_empty() {
        return Err(format!(
            "plate '{plate_name}' contains no verified modules or sub-plates"
        ));
    }

    let entrypoint = resolve_plate_entrypoint(
        plate_name,
        &plate_dir,
        manifest_entrypoint.as_ref(),
        &members,
    )?;
    let merkle_hash = compute_merkle_hash(plate_name, &members);
    Ok(ResolvedPlate {
        name: plate_name.to_owned(),
        plate_dir,
        manifest_path,
        capabilities,
        budget,
        includes,
        entrypoint,
        members,
        merkle_hash,
    })
}

fn collect_plate_specs(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed to read '{}': {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("dir entry error in '{}': {e}", dir.display()))?
            .path();
        if path.is_dir() {
            if recursive && path.file_name().and_then(|n| n.to_str()) != Some(TRN_DIR_NAME) {
                out.extend(collect_plate_specs(&path, true)?);
            }
        } else if is_member_spec_file(&path) {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

pub(crate) fn is_member_spec_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name == PLATE_FILENAME {
        return false;
    }
    name.ends_with(".trn.md")
}

fn load_plate_member(plates_root: &Path, spec_path: &Path) -> Result<PlateMember, String> {
    let spec_raw = fs::read_to_string(spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut spec = parse_spec(&spec_raw)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;

    // Apply ancestor `_plate.trn.md` ceilings from `plates_root` down to `spec_path.parent()`.
    for pol_path in ancestor_policies(plates_root, spec_path) {
        let pol_raw = fs::read_to_string(&pol_path)
            .map_err(|e| format!("failed to read '{}': {e}", pol_path.display()))?;
        let pol = parse_spec(&pol_raw)
            .map_err(|e| format!("failed to parse '{}': {e}", pol_path.display()))?;
        let label = pol_path.display().to_string();
        let (tightened, pol_failures) = apply_policy_ceiling(&pol, &label, &spec);
        if let Some(first) = pol_failures.first() {
            return Err(format!(
                "policy '{}' violated by '{}': {}",
                label, spec.name, first.message
            ));
        }
        spec = tightened;
    }

    let module_path = resolve_spec_module_path(spec_path);
    let mod_raw = fs::read_to_string(&module_path).map_err(|e| {
        format!(
            "plate member '{}' missing implementation '{}': {e}",
            spec.name,
            module_path.display()
        )
    })?;
    let module = parse_module(&mod_raw)
        .map_err(|e| format!("failed to parse '{}': {e}", module_path.display()))?;

    let spec_hash = blake3::hash(spec_raw.as_bytes()).to_hex().to_string();
    let canonical_ir = format_module(&module);
    let module_hash = blake3::hash(canonical_ir.as_bytes()).to_hex().to_string();

    Ok(PlateMember {
        namespace: spec.name.clone(),
        spec_path: spec_path.to_path_buf(),
        module_path,
        spec,
        module,
        spec_hash,
        module_hash,
    })
}

fn ancestor_policies(specs_root: &Path, spec_path: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut cur = spec_path.parent();
    while let Some(d) = cur {
        dirs.push(d.to_path_buf());
        if d == specs_root {
            break;
        }
        cur = d.parent();
    }
    dirs.reverse();
    let mut policies = Vec::new();
    for d in dirs {
        let p = d.join(PLATE_FILENAME);
        if p.is_file() {
            policies.push(p);
        }
    }
    policies
}

fn enforce_plate_ceiling(
    plate_name: &str,
    ceiling: &CapabilityPolicy,
    member: &PlateMember,
) -> Result<(), String> {
    let cap_flags = pack_cap_flags(ceiling);
    for func in &member.module.functions {
        let fn_mask = effects_to_mask(&func.effects);
        if fn_mask == 0 {
            continue;
        }
        let bad = check_module_caps_self_hosted(cap_flags, fn_mask)
            .map_err(|e| format!("self-hosted plate_linker.wasm cap check failed: {e}"))?;
        if let Some(eff) = mask_to_effects(bad).into_iter().next() {
            return Err(format!(
                "plate '{plate_name}' ceiling denies capability '{eff}' used by '{}::{}'",
                member.namespace, func.name
            ));
        }
    }
    Ok(())
}

fn compute_merkle_hash(plate_name: &str, members: &BTreeMap<String, PlateMember>) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"terrane-plate-v1\n");
    hasher.update(plate_name.as_bytes());
    hasher.update(b"\n");
    for (ns, m) in members {
        hasher.update(ns.as_bytes());
        hasher.update(b":");
        hasher.update(m.spec_hash.as_bytes());
        hasher.update(b":");
        hasher.update(m.module_hash.as_bytes());
        hasher.update(b"\n");
    }
    hasher.finalize().to_hex().to_string()
}
