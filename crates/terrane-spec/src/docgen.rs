//! Rustdoc-style static HTML API documentation generator (`terrane doc`) driven directly
//! from Executable Markdown (`.trn.md`) specifications, `_policy.trn.md` ceilings, and
//! `_plate.trn.md` manifests.

use crate::ast::Spec;
use crate::docgen_tlv::{encode_index_tlv, encode_module_tlv};
use crate::parse_spec;
use crate::plate::{PLATE_FILENAME, PlateManifest, parse_plate_manifest};
use crate::policy::{POLICY_FILENAME, apply_policy_ceiling};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane_wasm::{
    emit_doc_css_self_hosted, render_doc_index_self_hosted, render_doc_module_self_hosted,
};

/// Summary returned after generating a static HTML API documentation site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocGenReport {
    /// Output directory where HTML & CSS files were written.
    pub out_dir: String,
    /// Number of `.trn.md` module specs documented.
    pub modules_documented: usize,
    /// Number of `_plate.trn.md` manifests indexed.
    pub plates_indexed: usize,
    /// Total exported functions documented across all modules.
    pub functions_documented: usize,
}

pub(crate) struct DocModule {
    pub(crate) slug: String,
    pub(crate) spec: Spec,
    pub(crate) effective_spec: Spec,
    pub(crate) policies: Vec<String>,
}

/// Walks `specs_dir` recursively and generates a complete, searchable Rustdoc-style
/// static HTML API documentation site in `out_dir`.
///
/// # Errors
/// Returns an error if `specs_dir` cannot be read, any spec/policy/plate fails to parse,
/// or output files cannot be written to `out_dir`.
pub fn generate_api_docs(specs_dir: &Path, out_dir: &Path) -> Result<DocGenReport, String> {
    let mut spec_paths = Vec::new();
    let mut plate_paths = Vec::new();
    let mut policies_by_dir: BTreeMap<PathBuf, (String, Spec)> = BTreeMap::new();
    collect_doc_inputs(
        specs_dir,
        &mut spec_paths,
        &mut plate_paths,
        &mut policies_by_dir,
    )?;
    spec_paths.sort();
    plate_paths.sort();

    let mut plates: Vec<PlateManifest> = Vec::with_capacity(plate_paths.len());
    for p in &plate_paths {
        let raw =
            fs::read_to_string(p).map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
        let manifest = parse_plate_manifest(&raw)
            .map_err(|e| format!("failed to parse plate '{}': {e}", p.display()))?;
        plates.push(manifest);
    }
    plates.sort_by(|a, b| a.name.cmp(&b.name));

    let mut seen_slugs = std::collections::BTreeMap::new();
    let mut modules: Vec<DocModule> = Vec::with_capacity(spec_paths.len());
    for p in &spec_paths {
        let raw =
            fs::read_to_string(p).map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
        let spec =
            parse_spec(&raw).map_err(|e| format!("failed to parse spec '{}': {e}", p.display()))?;
        let (effective_spec, applied) =
            resolve_effective_spec(specs_dir, p, &spec, &policies_by_dir);
        let slug = namespace_to_slug(&spec.name);
        if let Some(prev) = seen_slugs.insert(slug.clone(), spec.name.clone()) {
            return Err(format!(
                "docgen slug collision '{slug}' between '{prev}' and '{}'",
                spec.name
            ));
        }
        modules.push(DocModule {
            slug,
            spec,
            effective_spec,
            policies: applied,
        });
    }
    modules.sort_by(|a, b| a.spec.name.cmp(&b.spec.name));

    let modules_dir = out_dir.join("modules");
    fs::create_dir_all(&modules_dir)
        .map_err(|e| format!("failed to create '{}': {e}", modules_dir.display()))?;

    let css = emit_doc_css_self_hosted()
        .map_err(|e| format!("self-hosted doc_emit.wasm CSS failed: {e}"))?;
    fs::write(out_dir.join("style.css"), css)
        .map_err(|e| format!("failed to write style.css: {e}"))?;

    let index_tlv = encode_index_tlv(&plates, &modules)?;
    let index_html = render_doc_index_self_hosted(&index_tlv)
        .map_err(|e| format!("self-hosted doc_emit.wasm index render failed: {e}"))?;
    fs::write(out_dir.join("index.html"), index_html)
        .map_err(|e| format!("failed to write index.html: {e}"))?;

    let mut functions_documented = 0usize;
    for m in &modules {
        functions_documented += m.spec.exports.len();
        let mod_tlv = encode_module_tlv(m, &modules)?;
        let html = render_doc_module_self_hosted(&mod_tlv).map_err(|e| {
            format!(
                "self-hosted doc_emit.wasm render '{}' failed: {e}",
                m.spec.name
            )
        })?;
        let target = modules_dir.join(format!("{}.html", m.slug));
        fs::write(&target, html)
            .map_err(|e| format!("failed to write '{}': {e}", target.display()))?;
    }

    Ok(DocGenReport {
        out_dir: out_dir.display().to_string(),
        modules_documented: modules.len(),
        plates_indexed: plates.len(),
        functions_documented,
    })
}

fn collect_doc_inputs(
    dir: &Path,
    spec_paths: &mut Vec<PathBuf>,
    plate_paths: &mut Vec<PathBuf>,
    policies_by_dir: &mut BTreeMap<PathBuf, (String, Spec)>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry error in '{}': {e}", dir.display()))?;
        let ft = entry
            .file_type()
            .map_err(|e| format!("failed to inspect '{}': {e}", entry.path().display()))?;
        let path = entry.path();
        if ft.is_dir() {
            collect_doc_inputs(&path, spec_paths, plate_paths, policies_by_dir)?;
            continue;
        }
        if ft.is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == POLICY_FILENAME {
            let raw = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
            let pol = parse_spec(&raw)
                .map_err(|e| format!("failed to parse policy '{}': {e}", path.display()))?;
            policies_by_dir.insert(dir.to_path_buf(), (pol.name.clone(), pol));
        } else if name == PLATE_FILENAME {
            plate_paths.push(path);
        } else if name.ends_with(".trn.md") {
            spec_paths.push(path);
        }
    }
    Ok(())
}

fn resolve_effective_spec(
    specs_dir: &Path,
    spec_path: &Path,
    spec: &Spec,
    policies_by_dir: &BTreeMap<PathBuf, (String, Spec)>,
) -> (Spec, Vec<String>) {
    let mut dirs = Vec::new();
    let mut cur = spec_path.parent();
    while let Some(d) = cur {
        dirs.push(d.to_path_buf());
        if d == specs_dir {
            break;
        }
        cur = d.parent();
    }
    dirs.reverse();

    let mut effective = spec.clone();
    let mut applied = Vec::new();
    for d in dirs {
        if let Some((label, pol)) = policies_by_dir.get(&d) {
            let (next, _) = apply_policy_ceiling(pol, label, &effective);
            effective = next;
            applied.push(label.clone());
        }
    }
    (effective, applied)
}

pub(crate) fn namespace_to_slug(ns: &str) -> String {
    let mut out = String::with_capacity(ns.len());
    for c in ns.chars() {
        if c == '/' {
            out.push_str("__");
        } else if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else {
            out.push('-');
        }
    }
    out
}
