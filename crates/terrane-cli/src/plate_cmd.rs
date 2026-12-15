//! CLI subcommands for inspecting and verifying Terrane **Plates** (`_plate.trn.md`).

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane_ir::Module;
use terrane_smt::Z3Config;
use terrane_spec::{VerifyConfig, load_plate, parse_spec, resolve_and_link, verify_directory};
use terrane_wasm::{
    RunConfig, check_module_self_hosted, emit_wasm_with_exports, parse_module, precompile_aot,
    run_wasm,
};

#[derive(Subcommand)]
pub(crate) enum PlateAction {
    /// Inspect a plate or meta-plate, listing bundled sub-plates, member modules, capability ceiling, and BLAKE3 Merkle root.
    Inspect {
        /// Plate namespace (e.g., `std`, `std/core`, `std/alloc`).
        name: String,
        /// Root directory containing plate specs (default: `plates`).
        #[arg(long, alias = "specs-dir", default_value = "plates")]
        plates_dir: PathBuf,
        /// Root directory containing plate `.trn` implementations (default: `.trn`).
        #[arg(long, alias = "src-dir", default_value = ".trn")]
        trn_dir: PathBuf,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
    },
    /// Verify every module and policy ceiling inside a plate (and all bundled sub-plates).
    Verify {
        /// Plate namespace (e.g., `std`, `std/core`, `std/alloc`).
        name: String,
        /// Root directory containing plate specs (default: `plates`).
        #[arg(long, alias = "specs-dir", default_value = "plates")]
        plates_dir: PathBuf,
        /// Root directory containing plate `.trn` implementations (default: `.trn`).
        #[arg(long, alias = "src-dir", default_value = ".trn")]
        trn_dir: PathBuf,
        /// Path or command name for the Z3 solver binary.
        #[arg(long, default_value = "z3")]
        z3: String,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn cmd_plate(action: PlateAction) -> Result<()> {
    match action {
        PlateAction::Inspect {
            name,
            plates_dir,
            trn_dir,
            json,
        } => {
            let plate = load_plate(&name, &plates_dir, &trn_dir).map_err(anyhow::Error::msg)?;
            let summary = plate.summary();
            if json {
                println!("{}", serde_json::to_string_pretty(&summary)?);
            } else {
                println!("plate: {}", summary.name);
                println!("merkle: blake3:{}", summary.merkle_hash);
                let effs = summary.allowed_effects.as_ref().map_or_else(
                    || "unconstrained".to_owned(),
                    |e| {
                        if e.is_empty() {
                            "none (pure)".to_owned()
                        } else {
                            e.join(", ")
                        }
                    },
                );
                println!("permissions: {effs}");
                if !summary.includes.is_empty() {
                    println!("includes: {}", summary.includes.join(", "));
                }
                println!("members ({}):", summary.members.len());
                for ns in &summary.members {
                    let m = &plate.members[ns];
                    println!(
                        "  - {ns}  (fns={}, mod=blake3:{})",
                        m.module.functions.len(),
                        &m.module_hash[..12]
                    );
                }
            }
            Ok(())
        }
        PlateAction::Verify {
            name,
            plates_dir,
            trn_dir,
            z3,
            json,
        } => {
            // First validate the plate manifest, includes, capability ceiling, and Merkle hash.
            let plate = load_plate(&name, &plates_dir, &trn_dir).map_err(anyhow::Error::msg)?;
            let plate_specs = plates_dir.join(&name);
            let plate_src = trn_dir.join(&name);
            let cfg = VerifyConfig {
                z3: Z3Config {
                    binary: z3,
                    ..Z3Config::default()
                },
                plate_search_roots: vec![(plates_dir, trn_dir)],
                ..VerifyConfig::default()
            };
            let report =
                verify_directory(&plate_specs, &plate_src, &cfg).map_err(anyhow::Error::msg)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                for entry in &report.results {
                    let tag = if entry.report.passed { "OK" } else { "FAIL" };
                    println!(
                        "  [{tag}] {} (proofs={}/{}, scenarios={}, wasm={}B)",
                        entry.report.spec,
                        entry.report.obligations_proved,
                        entry.report.obligations_total,
                        entry.report.scenarios_passed,
                        entry.report.wasm_bytes.unwrap_or(0),
                    );
                    for f in &entry.report.failures {
                        eprintln!("       [{}] {}", f.stage, f.message);
                    }
                }
                if report.passed {
                    println!(
                        "plate verify ok: '{}' ({}/{} modules passed, blake3:{})",
                        plate.name,
                        report.specs_checked,
                        report.specs_checked,
                        &plate.merkle_hash[..16]
                    );
                } else {
                    eprintln!("plate verify FAILED: '{}'", plate.name);
                }
            }
            if !report.passed {
                bail!("plate verification failed");
            }
            Ok(())
        }
    }
}

pub(crate) fn load_module_maybe_linked(
    file: &Path,
    spec_path: Option<&Path>,
) -> Result<(Module, Option<BTreeSet<String>>)> {
    let src =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let module = parse_module(&src).map_err(anyhow::Error::from)?;
    let Some(sp) = spec_path else {
        return Ok((module, None));
    };
    let spec_src =
        fs::read_to_string(sp).with_context(|| format!("failed to read '{}'", sp.display()))?;
    let spec = parse_spec(&spec_src)?;
    let public_exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
    if spec.deps.is_empty() {
        return Ok((module, Some(public_exports)));
    }
    let linked = resolve_and_link(&spec, &module, &VerifyConfig::default().plate_search_roots)
        .map_err(|errs| {
            let msgs: Vec<String> = errs.into_iter().map(|e| e.message).collect();
            anyhow::anyhow!("dependency linking failed:\n  {}", msgs.join("\n  "))
        })?;
    Ok((linked.module, Some(public_exports)))
}

pub(crate) fn cmd_emit_linked(
    file: &Path,
    spec: Option<&Path>,
    out: &Path,
    aot: bool,
) -> Result<()> {
    let (module, public_exports) = load_module_maybe_linked(file, spec)?;
    let check = check_module_self_hosted(&module)?;
    if !check.ok {
        bail!("cannot emit Wasm for module with static check errors");
    }
    let wasm = emit_wasm_with_exports(&module, public_exports.as_ref())?;
    let bytes = if aot { precompile_aot(&wasm)? } else { wasm };
    fs::write(out, &bytes)
        .with_context(|| format!("failed to write output '{}'", out.display()))?;
    let kind = if aot {
        "Cranelift AOT (.cwasm)"
    } else {
        "WebAssembly (.wasm)"
    };
    println!("emitted {kind}: {} ({} bytes)", out.display(), bytes.len());
    Ok(())
}

pub(crate) fn cmd_run_linked(
    file: &Path,
    spec: Option<&Path>,
    function: &str,
    args: &[i64],
    seed: u64,
    fuel: u64,
    json: bool,
) -> Result<()> {
    let (module, public_exports) = load_module_maybe_linked(file, spec)?;
    let check = check_module_self_hosted(&module)?;
    if !check.ok {
        bail!("cannot run module with static check errors");
    }
    let wasm = emit_wasm_with_exports(&module, public_exports.as_ref())?;
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel,
        ..RunConfig::default()
    };
    let result = run_wasm(&wasm, function, args, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        if !result.stdout.is_empty() {
            print!("{}", result.stdout);
        }
        println!(
            "result={}  fuel={}  arena_bytes={}  io_log={:?}",
            result.return_value.as_deref().unwrap_or("unit"),
            result.fuel_consumed,
            result.arena_bytes_used,
            result.io_log
        );
    }
    Ok(())
}
