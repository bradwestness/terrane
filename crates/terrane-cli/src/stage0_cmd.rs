//! Legacy Stage-0 Rust CLI command handlers (`--stage0`, `graph`, `verify`, `wit`, `doc`).

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use terrane_check::check_module;
use terrane_ir::{GraphStore, Module, parse_module};
use terrane_smt::{ObligationStatus, Z3Config, prove_smt_bundle};
use terrane_spec::{
    VerifyConfig, export_wit, generate_api_docs, parse_spec, verify_directory,
    verify_module_against_spec,
};
use terrane_wasm::generate_vcs_for_module;

fn load_module(path: &Path) -> Result<Module> {
    let src =
        fs::read_to_string(path).with_context(|| format!("failed to read '{}'", path.display()))?;
    parse_module(&src).map_err(anyhow::Error::from)
}

pub(crate) fn cmd_check_stage0(file: &Path, json: bool) -> Result<()> {
    let module = load_module(file)?;
    let report = check_module(&module);
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.ok {
        println!(
            "check ok: module '{}' ({} functions)",
            module.name,
            module.functions.len()
        );
    } else {
        for d in &report.diagnostics {
            eprintln!(
                "[{}] {} ({}:{}:{}): {}\n  help: {}",
                d.code,
                d.function,
                file.display(),
                d.span.line,
                d.span.col,
                d.message,
                d.help
            );
        }
        for h in &report.holes {
            eprintln!(
                "[HOLE] ?{} in {} (expected: {:?}, effects: {:?})",
                h.name, h.function, h.expected_type, h.available_effects
            );
        }
    }
    if !report.ok {
        bail!("check failed");
    }
    Ok(())
}

pub(crate) fn cmd_prove_stage0(file: &Path, json: bool, z3: String) -> Result<()> {
    let module = load_module(file)?;
    let check = check_module(&module);
    if !check.ok {
        bail!("cannot prove module with static check errors (run `terrane check`)");
    }
    let cfg = Z3Config {
        binary: z3,
        ..Z3Config::default()
    };
    let vcs = generate_vcs_for_module(&module)?;
    let report = prove_smt_bundle(&module.name, &vcs.smt_bundle, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "prove {}: {}/{} obligations proved",
            module.name, report.proved, report.total
        );
        for ob in &report.obligations {
            let tag = match ob.status {
                ObligationStatus::Proved => "PROVED",
                ObligationStatus::Counterexample => "COUNTEREXAMPLE",
                ObligationStatus::Unknown => "UNKNOWN",
            };
            println!(
                "  [{tag}] {} ({}) - {}",
                ob.function, ob.kind, ob.description
            );
            if let Some(ce) = &ob.counterexample {
                println!("    witness: {ce:?}");
            }
        }
    }
    if !report.all_proved {
        bail!("proof failed ({} obligation(s) unproved)", report.failed);
    }
    Ok(())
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
) -> Result<()> {
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        property_seed: seed,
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
    let spec = parse_spec(&spec_src)?;
    print!("{}", export_wit(&spec));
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
