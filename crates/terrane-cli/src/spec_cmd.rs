//! Spec, graph, WIT, and API documentation CLI command handlers (`graph`, `verify`, `wit`, `doc`).

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Component, Path, PathBuf};
use terrane_ir::{GraphStore, Module};
use terrane_smt::Z3Config;
use terrane_spec::{
    VerifyConfig, generate_api_docs, parse_spec, verify_directory, verify_module_against_spec,
};
use terrane_wasm::{SmtMode, export_wit_self_hosted, parse_module};

fn load_module(path: &Path) -> Result<Module> {
    let src =
        fs::read_to_string(path).with_context(|| format!("failed to read '{}'", path.display()))?;
    parse_module(&src).map_err(anyhow::Error::from)
}

/// Resolves the companion `.trn` file or directory for a `plates/` spec path by convention:
/// `plates/<rel>.trn.md` -> `.trn/<rel>.trn`, `plates/<dir>` -> `.trn/<dir>`.
pub(crate) fn resolve_trn_companion(spec: &Path) -> PathBuf {
    let comps: Vec<Component<'_>> = spec.components().collect();
    if let Some(plates_idx) = comps
        .iter()
        .rposition(|c| matches!(c, Component::Normal(os) if os.to_str() == Some("plates")))
    {
        let mut out = PathBuf::new();
        for (idx, comp) in comps.iter().enumerate() {
            if idx == plates_idx {
                out.push(".trn");
            } else {
                out.push(comp.as_os_str());
            }
        }
        return replace_trn_md_ext(out);
    }
    if spec
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".trn.md"))
    {
        return replace_trn_md_ext(spec.to_path_buf());
    }
    PathBuf::from(".trn")
}

fn replace_trn_md_ext(mut path: PathBuf) -> PathBuf {
    if let Some(name) = path.file_name().and_then(|n| n.to_str())
        && let Some(stem) = name.strip_suffix(".trn.md")
    {
        path.set_file_name(format!("{stem}.trn"));
    }
    path
}

pub(crate) fn cmd_graph(file: &Path, json: bool) -> Result<()> {
    let module = load_module(file)?;
    let store = GraphStore::from_module(&module);
    let snap = store.snapshot();
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
    } else {
        println!("module {}  root=#{}", snap.module, snap.root_hash.0);
        for n in &snap.nodes {
            println!(
                "  #{:<16} {:<20} eff=[{}] contracts={} callees={:?}",
                n.hash.0,
                n.name,
                n.effects.join(","),
                n.contract_count,
                n.callees
            );
        }
    }
    Ok(())
}

pub(crate) fn cmd_verify(
    spec_path: &Path,
    file: &Path,
    json: bool,
    z3: String,
    seed: u64,
    smt_mode: Option<SmtMode>,
) -> Result<()> {
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        property_seed: seed,
        smt_mode,
        ..VerifyConfig::default()
    };
    if spec_path.is_dir() || file.is_dir() {
        if !spec_path.is_dir() || !file.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be files, or both must be directories",
                spec_path.display(),
                file.display()
            );
        }
        return cmd_verify_dir(spec_path, file, json, &cfg);
    }

    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let spec = parse_spec(&spec_src)?;
    let module = load_module(file)?;
    let report = verify_module_against_spec(&spec, &module, &cfg);
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.passed {
        println!(
            "verify ok: '{}' satisfies spec '{}' (proofs={}/{}, scenarios={}, wasm={}B, peak_fuel={}, peak_arena={}B)",
            report.module,
            report.spec,
            report.obligations_proved,
            report.obligations_total,
            report.scenarios_passed,
            report.wasm_bytes.unwrap_or(0),
            report.peak_fuel,
            report.peak_arena_bytes
        );
    } else {
        eprintln!(
            "verify FAILED: '{}' violated spec '{}' ({} failure(s))",
            report.module,
            report.spec,
            report.failures.len()
        );
        for f in &report.failures {
            eprintln!("  [{}] {}", f.stage, f.message);
            if let Some(w) = &f.witness {
                eprintln!("    witness: {w:?}");
            }
        }
    }
    if !report.passed {
        bail!("spec verification failed");
    }
    Ok(())
}

fn cmd_verify_dir(specs_dir: &Path, src_dir: &Path, json: bool, cfg: &VerifyConfig) -> Result<()> {
    let dir_report =
        verify_directory(specs_dir, src_dir, cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
    if json {
        println!("{}", serde_json::to_string_pretty(&dir_report)?);
    } else {
        for entry in &dir_report.results {
            let r = &entry.report;
            let status = if r.passed { "OK" } else { "FAILED" };
            println!(
                "  [{status}] {} -> {} (proofs={}/{}, scenarios={}, wasm={}B, policies={})",
                r.spec,
                r.module,
                r.obligations_proved,
                r.obligations_total,
                r.scenarios_passed,
                r.wasm_bytes.unwrap_or(0),
                entry.applied_policies.len()
            );
            for f in &r.failures {
                eprintln!("    [{}] {}", f.stage, f.message);
            }
        }
        println!(
            "verify dir {}: {}/{} spec(s) passed ({} policy file(s) applied)",
            if dir_report.passed { "ok" } else { "FAILED" },
            dir_report
                .results
                .iter()
                .filter(|r| r.report.passed)
                .count(),
            dir_report.specs_checked,
            dir_report.policies_loaded
        );
    }
    if !dir_report.passed {
        bail!("directory spec verification failed");
    }
    Ok(())
}

pub(crate) fn cmd_wit(spec_path: &Path) -> Result<()> {
    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    print!("{}", export_wit_self_hosted(&spec_src)?);
    Ok(())
}

pub(crate) fn cmd_doc(specs_dir: &Path, out: &Path, json: bool) -> Result<()> {
    let report = generate_api_docs(specs_dir, out).map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "doc ok: {} modules, {} plates, {} functions -> {}",
            report.modules_documented,
            report.plates_indexed,
            report.functions_documented,
            report.out_dir
        );
    }
    Ok(())
}

pub(crate) fn parse_i64_args(raw: &str) -> Result<Vec<i64>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    trimmed
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<i64>()
                .with_context(|| format!("invalid integer argument '{part}'"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::resolve_trn_companion;
    use std::path::Path;

    #[test]
    fn resolve_trn_companion_maps_plates_tree_to_dot_trn() {
        assert_eq!(
            resolve_trn_companion(Path::new("plates")),
            Path::new(".trn")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("plates/std")),
            Path::new(".trn/std")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("plates/examples/arena_sum.trn.md")),
            Path::new(".trn/examples/arena_sum.trn")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("/repo/plates/compiler/ir_checker.trn.md")),
            Path::new("/repo/.trn/compiler/ir_checker.trn")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("custom/foo.trn.md")),
            Path::new("custom/foo.trn")
        );
    }
}
