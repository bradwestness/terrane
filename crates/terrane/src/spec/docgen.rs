//! Rustdoc-style static HTML API documentation generator (`terrane doc`) driven directly
//! from Executable Markdown (`.trn.md`) specifications via `spec_parser.wasm`,
//! `plate_linker.wasm`, and `doc_emit.wasm` (zero Stage-0 Rust `Spec` hydration or TLV re-encoding).

use crate::spec::ast::CapabilityPolicy;
use crate::spec::plate::{PLATE_FILENAME, PlateManifest, TRN_DIR_NAME, parse_plate_manifest};
use crate::spec::policy::mask_to_effects;
use crate::wasm::{
    apply_policy_ceiling_self_hosted, emit_doc_css_self_hosted,
    parse_markdown_spec_raw_self_hosted, render_doc_index_self_hosted,
    render_doc_module_from_spec_self_hosted,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SPEC_HDR: usize = 16;
const REC_STRIDE: usize = 6;
const REC_EXPORT: i64 = 1;
const REC_DOC: i64 = 13;

const TAG_IDX_META: u8 = 1;
const TAG_NAV_MOD: u8 = 2;
const TAG_PLATE_START: u8 = 3;
const TAG_CAP_PILL: u8 = 4;
const TAG_PLATE_END: u8 = 5;
const TAG_MOD_CARD_START: u8 = 6;
const TAG_MOD_CARD_END: u8 = 7;
const TAG_IDX_BODY: u8 = 8;
const TAG_PLATES_OPEN: u8 = 9;
const TAG_GRID_CLOSE: u8 = 10;
const TAG_MODS_OPEN: u8 = 11;
const TAG_SIDE_MOD: u8 = 23;
const TAG_POLICY: u8 = 24;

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

struct DocModule {
    slug: String,
    name: String,
    raw: String,
    spec_buf: Vec<i64>,
    first_doc: String,
    fn_names: Vec<String>,
    eff_caps: CapabilityPolicy,
    policies: Vec<String>,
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
    let mut policies_by_dir: BTreeMap<PathBuf, (String, [i64; 16])> = BTreeMap::new();
    collect_doc_inputs(
        specs_dir,
        &mut spec_paths,
        &mut plate_paths,
        &mut policies_by_dir,
    )?;
    spec_paths.sort();
    plate_paths.sort();

    let mut plates = Vec::with_capacity(plate_paths.len());
    for p in &plate_paths {
        let raw =
            fs::read_to_string(p).map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
        let manifest = parse_plate_manifest(&raw)
            .map_err(|e| format!("failed to parse plate '{}': {e}", p.display()))?;
        plates.push(manifest);
    }
    plates.sort_by(|a, b| a.name.cmp(&b.name));

    let mut seen_slugs = BTreeMap::new();
    let mut modules = Vec::with_capacity(spec_paths.len());
    for p in &spec_paths {
        let m = load_doc_module(specs_dir, p, &policies_by_dir)?;
        if let Some(prev) = seen_slugs.insert(m.slug.clone(), m.name.clone()) {
            return Err(format!(
                "docgen slug collision '{}' between '{prev}' and '{}'",
                m.slug, m.name
            ));
        }
        modules.push(m);
    }
    modules.sort_by(|a, b| a.name.cmp(&b.name));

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
        functions_documented += m.fn_names.len();
        let meta_tlv = encode_module_meta_tlv(m, &modules)?;
        let html =
            render_doc_module_from_spec_self_hosted(m.raw.as_bytes(), &m.spec_buf, &meta_tlv)
                .map_err(|e| {
                    format!("self-hosted doc_emit.wasm render '{}' failed: {e}", m.name)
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

fn parse_raw_spec(path: &Path) -> Result<(String, Vec<i64>, String), String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw).to_owned();
    let buf = parse_markdown_spec_raw_self_hosted(&trimmed)
        .map_err(|e| format!("spec_parser.wasm failed on '{}': {e}", path.display()))?;
    if buf.len() < SPEC_HDR || buf[0] != 0 {
        let code = buf.first().copied().unwrap_or(-1);
        let line = buf.get(1).copied().unwrap_or(1);
        return Err(format!(
            "failed to parse spec '{}' (code {code} at line {line})",
            path.display()
        ));
    }
    let name = span_str(&trimmed, buf[2], buf[3])
        .ok_or_else(|| format!("invalid module name span in '{}'", path.display()))?
        .to_owned();
    Ok((trimmed, buf, name))
}

fn load_doc_module(
    specs_dir: &Path,
    spec_path: &Path,
    policies_by_dir: &BTreeMap<PathBuf, (String, [i64; 16])>,
) -> Result<DocModule, String> {
    let (raw, mut spec_buf, name) = parse_raw_spec(spec_path)?;
    let (eff_hdr, policies) =
        resolve_effective_hdr(specs_dir, spec_path, &spec_buf, policies_by_dir)?;
    spec_buf[4..8].copy_from_slice(&eff_hdr[4..8]);

    let rec_count = usize::try_from(spec_buf[8]).unwrap_or(0);
    let mut fn_names = Vec::new();
    let mut first_doc = String::new();
    for idx in 0..rec_count {
        let base = SPEC_HDR + idx * REC_STRIDE;
        if base + REC_STRIDE > spec_buf.len() {
            break;
        }
        match spec_buf[base] {
            REC_EXPORT => {
                if let Some(s) = span_str(&raw, spec_buf[base + 1], spec_buf[base + 2]) {
                    fn_names.push(s.to_owned());
                }
            }
            REC_DOC if spec_buf[base + 1] < 0 && first_doc.is_empty() => {
                if let Some(s) = span_str(&raw, spec_buf[base + 2], spec_buf[base + 3]) {
                    let t = s.trim();
                    if !t.is_empty() {
                        t.clone_into(&mut first_doc);
                    }
                }
            }
            _ => {}
        }
    }

    let cap_flags = spec_buf[4];
    let has_allowlist = (cap_flags & 1) != 0;
    let allow_mask = u16::try_from((cap_flags >> 1) & 0xFFFF).unwrap_or(0);
    let deny_mask = u16::try_from((cap_flags >> 17) & 0xFFFF).unwrap_or(0);
    let eff_caps = CapabilityPolicy {
        has_allowlist,
        allow: mask_to_effects(allow_mask),
        deny: mask_to_effects(deny_mask),
    };

    Ok(DocModule {
        slug: namespace_to_slug(&name),
        name,
        raw,
        spec_buf,
        first_doc,
        fn_names,
        eff_caps,
        policies,
    })
}

fn collect_doc_inputs(
    dir: &Path,
    spec_paths: &mut Vec<PathBuf>,
    plate_paths: &mut Vec<PathBuf>,
    policies_by_dir: &mut BTreeMap<PathBuf, (String, [i64; 16])>,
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
            if path.file_name().and_then(|n| n.to_str()) != Some(TRN_DIR_NAME) {
                collect_doc_inputs(&path, spec_paths, plate_paths, policies_by_dir)?;
            }
            continue;
        }
        if ft.is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == PLATE_FILENAME {
            let (_, buf, pol_name) = parse_raw_spec(&path)?;
            let mut hdr = [0i64; 16];
            hdr.copy_from_slice(&buf[..16]);
            policies_by_dir.insert(dir.to_path_buf(), (pol_name, hdr));
            plate_paths.push(path);
        } else if name.ends_with(".trn.md") {
            spec_paths.push(path);
        }
    }
    Ok(())
}

fn resolve_effective_hdr(
    specs_dir: &Path,
    spec_path: &Path,
    spec_buf: &[i64],
    policies_by_dir: &BTreeMap<PathBuf, (String, [i64; 16])>,
) -> Result<([i64; 16], Vec<String>), String> {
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

    let mut eff = [0i64; 16];
    eff.copy_from_slice(&spec_buf[..16]);
    let mut applied = Vec::new();
    for d in dirs {
        if let Some((label, pol_hdr)) = policies_by_dir.get(&d) {
            let res = apply_policy_ceiling_self_hosted(pol_hdr, &eff)
                .map_err(|e| format!("plate_linker policy ceiling failed: {e}"))?;
            eff[4] = res.effective_cap_flags;
            eff[5] = res
                .effective_max_wasm_bytes
                .and_then(|v| i64::try_from(v).ok())
                .unwrap_or(-1);
            eff[6] = res.effective_max_arena_bytes.map_or(-1, i64::from);
            eff[7] = res
                .effective_max_fuel
                .and_then(|v| i64::try_from(v).ok())
                .unwrap_or(-1);
            applied.push(label.clone());
        }
    }
    Ok((eff, applied))
}

fn span_str(src: &str, s: i64, e: i64) -> Option<&str> {
    let a = usize::try_from(s).ok()?;
    let b = usize::try_from(e).ok()?;
    src.get(a..b)
}

fn push_rec(buf: &mut Vec<u8>, tag: u8, fields: &[&str]) -> Result<(), String> {
    buf.push(tag);
    buf.push(u8::try_from(fields.len()).unwrap_or(0));
    for f in fields {
        let len = u32::try_from(f.len())
            .map_err(|_| format!("docgen TLV field length {} exceeds u32::MAX", f.len()))?;
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(f.as_bytes());
    }
    Ok(())
}

fn push_cap_pills(buf: &mut Vec<u8>, caps: &CapabilityPolicy) -> Result<(), String> {
    if caps.has_allowlist && caps.allow.is_empty() {
        push_rec(buf, TAG_CAP_PILL, &["p", "pure (no effects)"])?;
    } else if !caps.allow.is_empty() {
        for eff in &caps.allow {
            push_rec(buf, TAG_CAP_PILL, &["c", &eff.to_string()])?;
        }
    } else {
        push_rec(buf, TAG_CAP_PILL, &["", "unrestricted"])?;
    }
    Ok(())
}

fn encode_index_tlv(plates: &[PlateManifest], modules: &[DocModule]) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(4096);
    let total_fns: usize = modules.iter().map(|m| m.fn_names.len()).sum();
    let (mc, pc, fc) = (
        modules.len().to_string(),
        plates.len().to_string(),
        total_fns.to_string(),
    );
    push_rec(&mut buf, TAG_IDX_META, &[&mc, &pc, &fc])?;
    for m in modules {
        push_rec(&mut buf, TAG_NAV_MOD, &[&m.slug, &m.name])?;
    }
    push_rec(&mut buf, TAG_IDX_BODY, &[])?;
    if !plates.is_empty() {
        push_rec(&mut buf, TAG_PLATES_OPEN, &[])?;
        for pl in plates {
            push_rec(
                &mut buf,
                TAG_PLATE_START,
                &[&pl.name.to_lowercase(), &pl.name],
            )?;
            push_cap_pills(&mut buf, &pl.capabilities)?;
            push_rec(&mut buf, TAG_PLATE_END, &[&pl.includes.join(", ")])?;
        }
        push_rec(&mut buf, TAG_GRID_CLOSE, &[])?;
    }
    push_rec(&mut buf, TAG_MODS_OPEN, &[])?;
    for m in modules {
        let hay = format!("{} {} {}", m.name, m.fn_names.join(" "), m.first_doc).to_lowercase();
        push_rec(
            &mut buf,
            TAG_MOD_CARD_START,
            &[&hay, &m.slug, &m.name, &m.first_doc],
        )?;
        push_cap_pills(&mut buf, &m.eff_caps)?;
        push_rec(&mut buf, TAG_MOD_CARD_END, &[&m.fn_names.len().to_string()])?;
    }
    push_rec(&mut buf, TAG_GRID_CLOSE, &[])?;
    Ok(buf)
}

fn encode_module_meta_tlv(m: &DocModule, all_modules: &[DocModule]) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(1024);
    for other in all_modules {
        let active = if other.slug == m.slug { "1" } else { "0" };
        push_rec(&mut buf, TAG_SIDE_MOD, &[&other.slug, &other.name, active])?;
    }
    for pol in &m.policies {
        push_rec(&mut buf, TAG_POLICY, &[pol])?;
    }
    Ok(buf)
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
