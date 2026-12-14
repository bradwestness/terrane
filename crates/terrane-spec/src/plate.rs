//! Terrane **Plates** — capability-bounded packages and recursive meta-package bundles
//! (`_plate.trnspec.md`) with deterministic BLAKE3 Merkle roots.
//!
//! A *plate* can hold `.trn` modules directly (e.g. `std/core`), bundle sub-plates via
//! `## Includes` (e.g. `std` bundling `std/core` + `std/alloc`), or both.

use crate::ast::{Budget, CapabilityPolicy, Spec};
use crate::markdown::is_valid_namespace;
use crate::markdown_helpers::{apply_limit_bullet, apply_permission_bullet, md_err};
use crate::parse_spec;
use crate::parser::SpecParseError;
use crate::policy::{POLICY_FILENAME, POLICY_TRNSPEC_FILENAME, apply_policy_ceiling};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use terrane_ir::{Module, format_module, parse_module};

/// Convention filename for a plate or meta-plate manifest inside a specs directory.
pub const PLATE_FILENAME: &str = "_plate.trnspec.md";

/// Parsed `_plate.trnspec.md` manifest declaring a plate's capability ceiling and bundled sub-plates.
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
    /// Optional explicit `_plate.trnspec.md` manifest path.
    pub manifest_path: Option<PathBuf>,
    /// Effective capability ceiling of the plate.
    pub capabilities: CapabilityPolicy,
    /// Direct sub-plates bundled by this plate.
    pub includes: Vec<String>,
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
            members: self.members.keys().cloned().collect(),
            allowed_effects,
        }
    }
}

/// Parses a `_plate.trnspec.md` manifest file.
pub fn parse_plate_manifest(input: &str) -> Result<PlateManifest, SpecParseError> {
    #[derive(Clone, Copy)]
    enum Sec {
        Preamble,
        Permissions,
        Limits,
        Includes,
    }

    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut name: Option<String> = None;
    let mut capabilities = CapabilityPolicy::default();
    let mut has_only = false;
    let mut budget = Budget::default();
    let mut seen_limits = BTreeSet::new();
    let mut includes = Vec::new();
    let mut seen_includes = BTreeSet::new();
    let mut sec = Sec::Preamble;
    let mut in_fence = false;

    for (idx, raw) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || line.is_empty() {
            continue;
        }
        if let Some(h1) = line.strip_prefix("# ") {
            if name.is_some() {
                return Err(md_err(line_no, "duplicate '# <plate>' heading"));
            }
            let n = h1.trim().trim_matches('`');
            if !is_valid_namespace(n) {
                return Err(md_err(line_no, format!("invalid plate namespace '{n}'")));
            }
            name = Some(n.to_owned());
            sec = Sec::Preamble;
            continue;
        }
        if let Some(h2) = line.strip_prefix("## ") {
            let h = h2.trim();
            sec = if h.eq_ignore_ascii_case("permissions") || h.eq_ignore_ascii_case("capabilities")
            {
                Sec::Permissions
            } else if h.eq_ignore_ascii_case("limits") || h.eq_ignore_ascii_case("budget") {
                Sec::Limits
            } else if h.eq_ignore_ascii_case("includes")
                || h.eq_ignore_ascii_case("bundles")
                || h.eq_ignore_ascii_case("plates")
            {
                Sec::Includes
            } else {
                return Err(md_err(
                    line_no,
                    format!(
                        "unknown section '## {h}' in _plate.trnspec.md; expected Permissions/Limits/Includes"
                    ),
                ));
            };
            continue;
        }
        let Some(bullet) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .map(str::trim)
        else {
            continue;
        };
        match sec {
            Sec::Preamble => {}
            Sec::Permissions => {
                apply_permission_bullet(bullet, line_no, &mut capabilities, &mut has_only)?;
            }
            Sec::Limits => {
                apply_limit_bullet(bullet, line_no, &mut budget, &mut seen_limits)?;
            }
            Sec::Includes => {
                let sub = bullet.trim_matches('`').trim();
                if !is_valid_namespace(sub) {
                    return Err(md_err(
                        line_no,
                        format!("invalid included sub-plate namespace '{sub}'"),
                    ));
                }
                if seen_includes.insert(sub.to_owned()) {
                    includes.push(sub.to_owned());
                }
            }
        }
    }

    let plate_name = name.ok_or_else(|| md_err(1, "missing '# <plate>' heading"))?;
    Ok(PlateManifest {
        name: plate_name,
        capabilities,
        budget,
        includes,
    })
}

/// Searches `search_roots` (`(specs_root, src_root)` pairs) to locate and resolve `plate_name`.
pub fn discover_plate(
    plate_name: &str,
    search_roots: &[(PathBuf, PathBuf)],
) -> Result<ResolvedPlate, String> {
    if !is_valid_namespace(plate_name) {
        return Err(format!("invalid plate namespace '{plate_name}'"));
    }
    for (specs_root, src_root) in search_roots {
        let candidate_specs = specs_root.join(plate_name);
        if candidate_specs.is_dir() {
            return load_plate(plate_name, specs_root, src_root);
        }
    }
    Err(format!(
        "plate '{plate_name}' not found in any configured search root"
    ))
}

/// Resolves a plate (and any recursively included sub-plates) under `(specs_root, src_root)`.
pub fn load_plate(
    plate_name: &str,
    specs_root: &Path,
    src_root: &Path,
) -> Result<ResolvedPlate, String> {
    let mut visiting = BTreeSet::new();
    load_plate_inner(plate_name, specs_root, src_root, &mut visiting)
}

fn load_plate_inner(
    plate_name: &str,
    specs_root: &Path,
    src_root: &Path,
    visiting: &mut BTreeSet<String>,
) -> Result<ResolvedPlate, String> {
    if !visiting.insert(plate_name.to_owned()) {
        return Err(format!(
            "cyclic plate include detected involving '{plate_name}'"
        ));
    }

    let plate_specs_dir = specs_root.join(plate_name);
    if !plate_specs_dir.is_dir() {
        visiting.remove(plate_name);
        return Err(format!(
            "plate '{plate_name}' specs directory '{}' does not exist",
            plate_specs_dir.display()
        ));
    }

    let manifest_file = plate_specs_dir.join(PLATE_FILENAME);
    let (manifest_path, capabilities, includes) = if manifest_file.is_file() {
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
            manifest.includes,
        )
    } else {
        (None, CapabilityPolicy::default(), Vec::new())
    };

    let mut members: BTreeMap<String, PlateMember> = BTreeMap::new();

    // 1. Recursively include any bundled sub-plates declared in `## Includes`.
    for sub_name in &includes {
        let sub = load_plate_inner(sub_name, specs_root, src_root, visiting)?;
        for (ns, member) in sub.members {
            enforce_plate_ceiling(plate_name, &capabilities, &member)?;
            members.insert(ns, member);
        }
    }

    // 2. Load any direct `.trnspec.md` / `.trnspec` modules inside this plate directory.
    let direct_specs = collect_plate_specs(&plate_specs_dir, includes.is_empty())?;
    for spec_path in direct_specs {
        let member = load_plate_member(specs_root, src_root, &spec_path)?;
        enforce_plate_ceiling(plate_name, &capabilities, &member)?;
        members.insert(member.namespace.clone(), member);
    }

    visiting.remove(plate_name);
    if members.is_empty() {
        return Err(format!(
            "plate '{plate_name}' contains no verified modules or sub-plates"
        ));
    }

    let merkle_hash = compute_merkle_hash(plate_name, &members);
    Ok(ResolvedPlate {
        name: plate_name.to_owned(),
        manifest_path,
        capabilities,
        includes,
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
            if recursive {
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
    if name == POLICY_FILENAME || name == POLICY_TRNSPEC_FILENAME || name == PLATE_FILENAME {
        return false;
    }
    name.ends_with(".trnspec.md") || name.ends_with(".trnspec")
}

fn load_plate_member(
    specs_root: &Path,
    src_root: &Path,
    spec_path: &Path,
) -> Result<PlateMember, String> {
    let spec_raw = fs::read_to_string(spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut spec = parse_spec(&spec_raw)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;

    // Apply ancestor `_policy.trnspec.md` ceilings from `specs_root` down to `spec_path.parent()`.
    for pol_path in ancestor_policies(specs_root, spec_path) {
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

    let rel_mod = format!("{}.trn", spec.name);
    let module_path = src_root.join(&rel_mod);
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
        for fname in [POLICY_FILENAME, POLICY_TRNSPEC_FILENAME] {
            let p = d.join(fname);
            if p.is_file() {
                policies.push(p);
            }
        }
    }
    policies
}

fn enforce_plate_ceiling(
    plate_name: &str,
    ceiling: &CapabilityPolicy,
    member: &PlateMember,
) -> Result<(), String> {
    for func in &member.module.functions {
        for &eff in &func.effects {
            if ceiling.deny.contains(&eff)
                || (ceiling.has_allowlist && !ceiling.allow.contains(&eff))
            {
                return Err(format!(
                    "plate '{plate_name}' ceiling denies capability '{eff}' used by '{}::{}'",
                    member.namespace, func.name
                ));
            }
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
