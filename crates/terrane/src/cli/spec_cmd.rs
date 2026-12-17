//! Spec, graph, WIT, and API documentation CLI command handlers (`graph`, `verify`, `wit`, `doc`).

use crate::cli::cli_workspace::{
    format_doc_summary_wasm, format_verify_summary_wasm, parse_i64_csv_wasm,
    resolve_spec_module_path_wasm,
};
use crate::cli::vm_report::{
    format_parse_error_report, format_verifiedmark_dir_report, format_verifiedmark_report,
};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::{GraphStore, Module};
use terrane::smt::Z3Config;
use terrane::spec::{
    PLATE_FILENAME, VerifyConfig, VerifyFailure, apply_ancestor_plate_ceilings,
    generate_api_docs_with_logo, parse_spec, verify_directory, verify_module_against_spec,
};
use terrane::wasm::{SmtMode, export_wit_self_hosted, parse_module};

fn load_module(path: &Path) -> Result<Module> {
    let src =
        fs::read_to_string(path).with_context(|| format!("failed to read '{}'", path.display()))?;
    parse_module(&src).map_err(anyhow::Error::from)
}

/// Auto-detects the default plates root: `plates` in a multi-plate workspace, or `.` in a
/// standalone single-plate repository whose root contains `_plate.trn.v.md`.
pub(crate) fn default_plates_root() -> PathBuf {
    let plates = PathBuf::from("plates");
    if plates.is_dir() {
        return plates;
    }
    if Path::new(PLATE_FILENAME).is_file() {
        return PathBuf::from(".");
    }
    plates
}

/// Resolves the companion `.trn` file or single-root plate directory for a spec path:
/// `<dir>/<name>.trn.v.md` -> `<dir>/.trn/<name>.trn` (with sibling `<dir>/<name>.trn` fallback),
/// and directories resolve to themselves (`plates/std` -> `plates/std`).
pub(crate) fn resolve_trn_companion(spec: &Path) -> PathBuf {
    let resolved = resolve_spec_module_path_wasm(spec);
    if resolved != spec && !resolved.is_file() {
        // Fallback to sibling `<dir>/<name>.trn` if `.trn/` subfolder doesn't exist
        if let Some(raw) = spec.to_str().and_then(|s| s.strip_suffix(".trn.v.md")) {
            let sibling = PathBuf::from(format!("{raw}.trn"));
            if sibling.is_file() {
                return sibling;
            }
        }
    }
    resolved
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
    let parsed_spec = match parse_spec(&spec_src) {
        Ok(s) => s,
        Err(e) => {
            if json {
                let diag = VerifyFailure {
                    stage: "parse".to_owned(),
                    message: e.to_string(),
                    witness: None,
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&format_parse_error_report(
                        &spec_path.display().to_string(),
                        &diag
                    ))?
                );
            }
            return Err(e.into());
        }
    };
    let (spec, policy_viols) = apply_ancestor_plate_ceilings(spec_path, &parsed_spec);
    let mut report = if spec.is_interface {
        verify_interface_spec_file(&spec, file)
    } else {
        let module = load_module(file)?;
        verify_module_against_spec(&spec, &module, &cfg)
    };
    if !policy_viols.is_empty() {
        report.passed = false;
        report.failures.extend(policy_viols);
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&format_verifiedmark_report(&report))?
        );
    } else if report.passed {
        println!(
            "{}",
            format_verify_summary_wasm(
                true,
                &report.module,
                &report.spec,
                report.obligations_proved,
                report.obligations_total,
                report.scenarios_passed,
                report.wasm_bytes.unwrap_or(0),
                report.peak_fuel,
                report.peak_arena_bytes,
            )?
        );
    } else {
        eprintln!(
            "{} ({} failure(s))",
            format_verify_summary_wasm(
                false,
                &report.module,
                &report.spec,
                report.obligations_proved,
                report.obligations_total,
                report.scenarios_passed,
                report.wasm_bytes.unwrap_or(0),
                report.peak_fuel,
                report.peak_arena_bytes,
            )?,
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

fn verify_interface_spec_file(
    spec: &terrane::spec::Spec,
    file: &Path,
) -> terrane::spec::VerifyReport {
    let mut failures = Vec::new();
    if file.is_file() {
        failures.push(terrane::spec::VerifyFailure {
            stage: "interface".to_owned(),
            message: format!(
                "interface spec '{}' must not have a companion .trn implementation ({})",
                spec.name,
                file.display()
            ),
            witness: None,
        });
    }
    terrane::spec::VerifyReport {
        spec: spec.name.clone(),
        module: "<interface>".to_owned(),
        passed: failures.is_empty(),
        obligations_proved: 0,
        obligations_total: 0,
        scenarios_passed: 0,
        extremal_probes_passed: 0,
        wasm_bytes: None,
        peak_fuel: 0,
        peak_arena_bytes: 0,
        failures,
    }
}

fn cmd_verify_dir(specs_dir: &Path, src_dir: &Path, json: bool, cfg: &VerifyConfig) -> Result<()> {
    let dir_report =
        verify_directory(specs_dir, src_dir, cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&format_verifiedmark_dir_report(&dir_report))?
        );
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

pub(crate) fn cmd_doc(specs_dir: &Path, out: &Path, logo: Option<&Path>, json: bool) -> Result<()> {
    let report = generate_api_docs_with_logo(specs_dir, out, logo).map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "{}",
            format_doc_summary_wasm(
                report.modules_documented,
                report.plates_indexed,
                report.functions_documented,
                &report.out_dir,
            )?
        );
    }
    Ok(())
}

pub(crate) fn parse_i64_args(raw: &str) -> Result<Vec<i64>> {
    parse_i64_csv_wasm(raw)
}

#[cfg(test)]
mod tests {
    use super::resolve_trn_companion;
    use std::path::Path;

    #[test]
    fn resolve_trn_companion_maps_standalone_plates() {
        assert_eq!(
            resolve_trn_companion(Path::new("plates")),
            Path::new("plates")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("plates/std")),
            Path::new("plates/std")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("plates/examples/arena_sum.trn.v.md")),
            Path::new("plates/examples/.trn/arena_sum.trn")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("/repo/plates/compiler/ir_checker.trn.v.md")),
            Path::new("/repo/plates/compiler/.trn/ir_checker.trn")
        );
        assert_eq!(
            resolve_trn_companion(Path::new("custom/foo.trn.v.md")),
            Path::new("custom/.trn/foo.trn")
        );
    }
}
