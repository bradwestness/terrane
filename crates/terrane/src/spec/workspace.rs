//! Convention-over-configuration recursive directory verification for hierarchical Terrane spec
//! trees and `.trn` modules.

use crate::ir::Module;
use crate::spec::ast::Spec;
use crate::spec::parse_spec;
use crate::spec::plate::{PLATE_FILENAME, TRN_DIR_NAME};
use crate::spec::policy::apply_policy_ceiling;
use crate::spec::verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
use crate::wasm::parse_module;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Verification result for a single spec discovered during recursive directory verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecCheckEntry {
    /// Path to the spec file.
    pub spec_path: String,
    /// Matched `.trn` implementation path (if resolved).
    pub module_path: Option<String>,
    /// Ancestor policy files enforced on this spec (outermost first).
    pub applied_policies: Vec<String>,
    /// Detailed verification report.
    pub report: VerifyReport,
}

/// Aggregated report from verifying an entire directory tree of specs against `.trn` modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryVerifyReport {
    /// Root specs directory walked.
    pub specs_dir: String,
    /// Root source directory searched for `.trn` modules.
    pub src_dir: String,
    /// `true` iff every discovered spec matched a module and passed all policy & verification gates.
    pub passed: bool,
    /// Total non-policy specs verified.
    pub specs_checked: usize,
    /// Total unique directory policy files loaded.
    pub policies_loaded: usize,
    /// Per-spec reports in deterministic sorted order.
    pub results: Vec<SpecCheckEntry>,
}

/// Recursively verifies all `.trn.md` files under `specs_dir` against matching
/// `.trn` modules under `src_dir`, automatically applying ancestor `_plate.trn.md` ceilings.
///
/// # Errors
/// Returns an error if either directory cannot be read, if no spec files are found under
/// `specs_dir`, or if any spec, policy, or `.trn` module fails to parse.
pub fn verify_directory(
    specs_dir: &Path,
    src_dir: &Path,
    cfg: &VerifyConfig,
) -> Result<DirectoryVerifyReport, String> {
    let mut spec_files = Vec::new();
    collect_files_matching(specs_dir, &mut spec_files, is_spec_file)?;
    spec_files.sort();
    if spec_files.is_empty() {
        return Err(format!(
            "no .trn.md files found under '{}'",
            specs_dir.display()
        ));
    }

    let mut trn_files = Vec::new();
    collect_files_matching(src_dir, &mut trn_files, is_trn_file)?;
    trn_files.sort();

    let module_index = build_module_index(src_dir, &trn_files)?;
    let (results, loaded_policies) =
        verify_specs_parallel(specs_dir, &spec_files, &module_index, cfg)?;

    let passed = results.iter().all(|r| r.report.passed);
    Ok(DirectoryVerifyReport {
        specs_dir: specs_dir.display().to_string(),
        src_dir: src_dir.display().to_string(),
        passed,
        specs_checked: results.len(),
        policies_loaded: loaded_policies.len(),
        results,
    })
}

fn verify_specs_parallel(
    specs_dir: &Path,
    spec_files: &[PathBuf],
    module_index: &ModuleIndex,
    cfg: &VerifyConfig,
) -> Result<(Vec<SpecCheckEntry>, BTreeSet<PathBuf>), String> {
    type SpecSlot = Option<Result<(SpecCheckEntry, BTreeSet<PathBuf>), String>>;
    if spec_files.len() <= 1 {
        let mut loaded_policies = BTreeSet::new();
        let mut results = Vec::with_capacity(spec_files.len());
        for spec_path in spec_files {
            results.push(verify_one_spec(
                specs_dir,
                spec_path,
                module_index,
                &mut loaded_policies,
                cfg,
            )?);
        }
        return Ok((results, loaded_policies));
    }

    let worker_count = std::thread::available_parallelism()
        .map_or(4, std::num::NonZeroUsize::get)
        .clamp(1, 8)
        .min(spec_files.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: std::sync::Mutex<Vec<SpecSlot>> =
        std::sync::Mutex::new((0..spec_files.len()).map(|_| None).collect());

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let next_ref = &next;
            let slots_ref = &slots;
            scope.spawn(move || {
                loop {
                    let idx = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= spec_files.len() {
                        break;
                    }
                    let mut local_policies = BTreeSet::new();
                    let res = verify_one_spec(
                        specs_dir,
                        &spec_files[idx],
                        module_index,
                        &mut local_policies,
                        cfg,
                    )
                    .map(|entry| (entry, local_policies));
                    let mut guard = slots_ref
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    guard[idx] = Some(res);
                }
            });
        }
    });

    let finished = slots
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut results = Vec::with_capacity(spec_files.len());
    let mut loaded_policies = BTreeSet::new();
    for slot in finished {
        let (entry, pols) =
            slot.ok_or_else(|| "parallel spec worker exited early".to_owned())??;
        loaded_policies.extend(pols);
        results.push(entry);
    }
    Ok((results, loaded_policies))
}

struct ModuleEntry {
    path: PathBuf,
    module: Module,
}

struct ModuleIndex {
    by_module_name: BTreeMap<String, Vec<ModuleEntry>>,
    by_rel_stem: BTreeMap<String, ModuleEntry>,
}

fn build_module_index(src_dir: &Path, trn_files: &[PathBuf]) -> Result<ModuleIndex, String> {
    let mut by_module_name: BTreeMap<String, Vec<ModuleEntry>> = BTreeMap::new();
    let mut by_rel_stem = BTreeMap::new();

    for path in trn_files {
        let src = fs::read_to_string(path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
        let module =
            parse_module(&src).map_err(|e| format!("failed to parse '{}': {e}", path.display()))?;

        if let Ok(rel) = path.strip_prefix(src_dir) {
            let normalized: PathBuf = rel
                .components()
                .filter(|c| c.as_os_str() != TRN_DIR_NAME)
                .collect();
            if let Some(stem) = normalized
                .with_extension("")
                .to_str()
                .map(|s| s.replace('\\', "/"))
            {
                by_rel_stem.insert(
                    stem,
                    ModuleEntry {
                        path: path.clone(),
                        module: module.clone(),
                    },
                );
            }
        }
        by_module_name
            .entry(module.name.clone())
            .or_default()
            .push(ModuleEntry {
                path: path.clone(),
                module,
            });
    }

    Ok(ModuleIndex {
        by_module_name,
        by_rel_stem,
    })
}

fn verify_one_spec(
    specs_dir: &Path,
    spec_path: &Path,
    module_index: &ModuleIndex,
    loaded_policies: &mut BTreeSet<PathBuf>,
    cfg: &VerifyConfig,
) -> Result<SpecCheckEntry, String> {
    let spec_src = fs::read_to_string(spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let spec = parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse spec '{}': {e}", spec_path.display()))?;

    let (effective_spec, mut policy_failures, applied_policies) =
        apply_ancestor_policies(specs_dir, spec_path, &spec, loaded_policies)?;

    let entry = match resolve_module_for_spec(specs_dir, spec_path, &spec, module_index) {
        Ok(entry) => entry,
        Err(reason) => {
            policy_failures.push(VerifyFailure {
                stage: "workspace".to_owned(),
                message: reason,
                witness: None,
            });
            return Ok(missing_module_entry(
                spec_path,
                &spec.name,
                applied_policies,
                policy_failures,
            ));
        }
    };

    let mut effective_cfg = cfg.clone();
    if !effective_spec.deps.is_empty() {
        let mut anc = spec_path.parent();
        while let Some(dir) = anc {
            if !dir.as_os_str().is_empty()
                && !effective_cfg.plate_search_roots.iter().any(|p| p == dir)
            {
                effective_cfg.plate_search_roots.push(dir.to_path_buf());
            }
            if dir.file_name().and_then(|n| n.to_str()) == Some("plates") {
                break;
            }
            anc = dir.parent();
        }
    }

    let mut report = verify_module_against_spec(&effective_spec, &entry.module, &effective_cfg);
    if !policy_failures.is_empty() {
        policy_failures.extend(report.failures);
        report.failures = policy_failures;
        report.passed = false;
    }

    Ok(SpecCheckEntry {
        spec_path: spec_path.display().to_string(),
        module_path: Some(entry.path.display().to_string()),
        applied_policies,
        report,
    })
}

fn apply_ancestor_policies(
    specs_dir: &Path,
    spec_path: &Path,
    spec: &Spec,
    loaded_policies: &mut BTreeSet<PathBuf>,
) -> Result<(Spec, Vec<VerifyFailure>, Vec<String>), String> {
    let policy_paths = ancestor_policy_paths(specs_dir, spec_path)?;
    let mut composed_policy: Option<(Spec, String)> = None;
    let mut failures = Vec::new();
    let mut applied_labels = Vec::new();

    for pol_path in policy_paths {
        let pol_spec = load_policy_file(&pol_path)?;
        let label = pol_path.display().to_string();
        loaded_policies.insert(pol_path);
        applied_labels.push(label.clone());

        composed_policy = Some(match composed_policy {
            None => (pol_spec, label),
            Some((parent_pol, parent_label)) => {
                let (tightened, violations) =
                    apply_policy_ceiling(&parent_pol, &parent_label, &pol_spec);
                failures.extend(violations);
                (tightened, format!("{parent_label} -> {label}"))
            }
        });
    }

    let effective_spec = match composed_policy {
        None => spec.clone(),
        Some((pol, label)) => {
            let (tightened, violations) = apply_policy_ceiling(&pol, &label, spec);
            failures.extend(violations);
            tightened
        }
    };

    Ok((effective_spec, failures, applied_labels))
}

fn load_policy_file(path: &Path) -> Result<Spec, String> {
    let src = fs::read_to_string(path)
        .map_err(|e| format!("failed to read policy '{}': {e}", path.display()))?;
    let spec = parse_spec(&src)
        .map_err(|e| format!("failed to parse policy '{}': {e}", path.display()))?;
    if !spec.exports.is_empty() || !spec.scenarios.is_empty() {
        return Err(format!(
            "policy file '{}' may only define Permissions/Capabilities and Limits/Budget (found {} export(s) and {} scenario(s))",
            path.display(),
            spec.exports.len(),
            spec.scenarios.len()
        ));
    }
    for eff in &spec.capabilities.allow {
        if spec.capabilities.deny.contains(eff) {
            return Err(format!(
                "policy file '{}' has conflicting capability '{eff}' (both allowed and denied)",
                path.display()
            ));
        }
    }
    Ok(spec)
}

fn missing_module_entry(
    spec_path: &Path,
    spec_name: &str,
    applied_policies: Vec<String>,
    failures: Vec<VerifyFailure>,
) -> SpecCheckEntry {
    SpecCheckEntry {
        spec_path: spec_path.display().to_string(),
        module_path: None,
        applied_policies,
        report: VerifyReport {
            spec: spec_name.to_owned(),
            module: "<missing>".to_owned(),
            passed: false,
            obligations_proved: 0,
            obligations_total: 0,
            scenarios_passed: 0,
            extremal_probes_passed: 0,
            wasm_bytes: None,
            peak_fuel: 0,
            peak_arena_bytes: 0,
            failures,
        },
    }
}

fn resolve_module_for_spec<'a>(
    specs_dir: &Path,
    spec_path: &Path,
    spec: &Spec,
    index: &'a ModuleIndex,
) -> Result<&'a ModuleEntry, String> {
    if let Some(matches) = index.by_module_name.get(&spec.name) {
        if matches.len() == 1 {
            return Ok(&matches[0]);
        }
        let paths: Vec<String> = matches
            .iter()
            .map(|m| m.path.display().to_string())
            .collect();
        return Err(format!(
            "ambiguous module '{}': declared in multiple .trn files ({})",
            spec.name,
            paths.join(", ")
        ));
    }

    if let Ok(rel) = spec_path.strip_prefix(specs_dir) {
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let stem = rel_str.strip_suffix(".trn.md").unwrap_or(&rel_str);
        if let Some(entry) = index.by_rel_stem.get(stem) {
            return Ok(entry);
        }
    }

    Err(format!(
        "no matching .trn module found for spec '{}' ({})",
        spec.name,
        spec_path.display()
    ))
}

fn ancestor_policy_paths(root: &Path, spec_path: &Path) -> Result<Vec<PathBuf>, String> {
    let rel = spec_path.strip_prefix(root).map_err(|_| {
        format!(
            "spec path '{}' is outside specs root '{}'",
            spec_path.display(),
            root.display()
        )
    })?;

    let mut dirs = vec![root.to_path_buf()];
    let mut cur = root.to_path_buf();
    if let Some(rel_parent) = rel.parent() {
        for comp in rel_parent.components() {
            cur.push(comp);
            dirs.push(cur.clone());
        }
    }

    let mut policies = Vec::new();
    for dir in dirs {
        let md = dir.join(PLATE_FILENAME);
        if md.is_file() {
            policies.push(md);
        }
    }
    Ok(policies)
}

fn collect_files_matching(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    predicate: fn(&Path) -> bool,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("directory entry error in '{}': {e}", dir.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|e| format!("failed to inspect '{}': {e}", entry.path().display()))?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_files_matching(&path, out, predicate)?;
        } else if !file_type.is_symlink() && predicate(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn is_spec_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name == PLATE_FILENAME {
        return false;
    }
    name.ends_with(".trn.md")
}

fn is_trn_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("trn")
}
