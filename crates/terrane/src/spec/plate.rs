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
use crate::spec::markdown::md_err;
use crate::spec::parse_spec;
use crate::spec::plate_plan::{inspect_plate, unpack_policy_and_budget};
use crate::wasm::tlv::TlvReader;
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, parse_module, run_wasm_args,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
        500_000_000,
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

/// Parses a `_plate.trn.v.md` manifest file via self-hosted `cli.wasm::parse_plate_manifest`.
pub fn parse_plate_manifest(input: &str) -> Result<PlateManifest, SpecParseError> {
    let raw = call_cli_bytes(
        "parse_plate_manifest",
        &[WasmArg::Bytes(input.as_bytes())],
        100_000_000,
    )
    .map_err(|e| {
        md_err(
            1,
            format!("self-hosted cli.wasm::parse_plate_manifest failed: {e}"),
        )
    })?;
    let mut r = TlvReader::new(&raw, "parse_plate_manifest");
    let e = |err: crate::wasm::RuntimeError| md_err(1, err.to_string());
    if r.read_u8().map_err(e)? != 0 {
        let line = r.read_u32().map_err(e)?;
        let msg = String::from_utf8_lossy(r.rest()).into_owned();
        return Err(md_err(line, msg));
    }
    let name = r.read_str().map_err(e)?;
    let (capabilities, mut budget) = unpack_policy_and_budget(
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
    let includes = r.read_str_list().map_err(e)?;
    let entrypoint = if r.read_u8().map_err(e)? != 0 {
        Some(PlateEntrypoint {
            module: r.read_str().map_err(e)?,
            function: r.read_str().map_err(e)?,
        })
    } else {
        None
    };
    let bcnt = r.read_u32().map_err(e)?;
    let mut bindings = BTreeMap::new();
    for _ in 0..bcnt {
        bindings.insert(r.read_str().map_err(e)?, r.read_str().map_err(e)?);
    }
    Ok(PlateManifest {
        name,
        capabilities,
        budget,
        includes,
        entrypoint,
        bindings,
    })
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

/// Resolves an optional CLI Plate target (name, directory path, or `None` for auto-detection)
/// into `(plate_name, plates_root)` for both multi-Plate workspaces and single-Plate root repos.
pub fn resolve_plate_target(
    target: Option<&Path>,
    default_plates_dir: &Path,
) -> Result<(String, PathBuf), String> {
    if let Some(raw) = target {
        return resolve_explicit_target(raw, default_plates_dir);
    }
    let root_manifest = Path::new(PLATE_FILENAME);
    if root_manifest.is_file() {
        let raw = fs::read_to_string(root_manifest)
            .map_err(|e| format!("failed to read '{PLATE_FILENAME}': {e}"))?;
        let manifest = parse_plate_manifest(&raw)
            .map_err(|e| format!("failed to parse '{PLATE_FILENAME}': {e}"))?;
        return Ok((manifest.name, PathBuf::from(".")));
    }
    if default_plates_dir.is_dir() {
        let executables = discover_executable_plates(default_plates_dir)?;
        if executables.len() == 1 {
            return Ok((executables[0].clone(), default_plates_dir.to_path_buf()));
        }
        if executables.len() > 1 {
            return Err(format!(
                "multiple executable plates found under '{}': {}; specify one explicitly",
                default_plates_dir.display(),
                executables.join(", ")
            ));
        }
    }
    Err(format!(
        "no executable plate found in '.' or '{}'; add 'main.trn.v.md' exporting 'main' or declare '## Entrypoint' in '_plate.trn.v.md'",
        default_plates_dir.display()
    ))
}

fn non_empty_root(p: &Path) -> PathBuf {
    if p.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        p.to_path_buf()
    }
}

fn resolve_explicit_target(
    raw: &Path,
    default_plates_dir: &Path,
) -> Result<(String, PathBuf), String> {
    if raw.is_dir() {
        let mp = raw.join(PLATE_FILENAME);
        if mp.is_file() {
            let text = fs::read_to_string(&mp)
                .map_err(|e| format!("failed to read '{}': {e}", mp.display()))?;
            let m = parse_plate_manifest(&text)
                .map_err(|e| format!("failed to parse '{}': {e}", mp.display()))?;
            let root = if raw.ends_with(&m.name) {
                let mut cur = raw;
                for _ in m.name.split('/') {
                    cur = cur.parent().unwrap_or(Path::new(""));
                }
                non_empty_root(cur)
            } else {
                raw.to_path_buf()
            };
            return Ok((m.name, root));
        }
        if let Ok(rel) = raw.strip_prefix(default_plates_dir) {
            let name = rel.to_string_lossy().replace('\\', "/");
            if !name.is_empty() {
                return Ok((name, default_plates_dir.to_path_buf()));
            }
        }
        if let (Some(parent), Some(leaf)) = (raw.parent(), raw.file_name().and_then(|n| n.to_str()))
        {
            return Ok((leaf.to_owned(), non_empty_root(parent)));
        }
    }
    let plate_name = raw.to_string_lossy().replace('\\', "/");
    if default_plates_dir.join(&plate_name).is_dir() {
        return Ok((plate_name, default_plates_dir.to_path_buf()));
    }
    if Path::new(PLATE_FILENAME).is_file()
        && let Ok(text) = fs::read_to_string(PLATE_FILENAME)
        && let Ok(m) = parse_plate_manifest(&text)
        && m.name == plate_name
    {
        return Ok((plate_name, PathBuf::from(".")));
    }
    Err(format!(
        "plate '{}' not found (checked '{}' and '{}/{}')",
        raw.display(),
        raw.display(),
        default_plates_dir.display(),
        plate_name
    ))
}

fn discover_executable_plates(root: &Path) -> Result<Vec<String>, String> {
    let _ = fs::read_dir(root).map_err(|e| format!("failed to read '{}': {e}", root.display()))?;
    let cfg = RunConfig {
        fuel_limit: 4_000_000_000,
        fs_host_root: Some(root.to_path_buf()),
        fs_read_only: true,
        fs_max_file_bytes: 4 * 1024 * 1024,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "discover_executable_plates",
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted cli.wasm::discover_executable_plates failed: {e}"))?
    .output_bytes
    .ok_or_else(|| "cli.wasm::discover_executable_plates returned no bytes".to_owned())?;
    let Some((&0, rest)) = raw.split_first() else {
        return Err("cli.wasm::discover_executable_plates returned error status".to_owned());
    };
    let mut r = TlvReader::new(rest, "discover_executable_plates");
    let found = r.read_str_list().map_err(|e| e.to_string())?;
    r.expect_eof().map_err(|e| e.to_string())?;
    Ok(found)
}
