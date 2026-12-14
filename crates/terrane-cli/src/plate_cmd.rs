//! CLI subcommands for inspecting and verifying Terrane **Plates** (`_plate.trnspec.md`).

use anyhow::{Result, bail};
use clap::Subcommand;
use std::path::PathBuf;
use terrane_smt::Z3Config;
use terrane_spec::{VerifyConfig, load_plate, verify_directory};

#[derive(Subcommand)]
pub(crate) enum PlateAction {
    /// Inspect a plate or meta-plate, listing bundled sub-plates, member modules, capability ceiling, and BLAKE3 Merkle root.
    Inspect {
        /// Plate namespace (e.g., `std`, `std/core`, `std/alloc`).
        name: String,
        /// Root directory containing plate specs (default: `specs`).
        #[arg(long, default_value = "specs")]
        specs_dir: PathBuf,
        /// Root directory containing plate `.trn` sources (default: `.`).
        #[arg(long, default_value = ".")]
        src_dir: PathBuf,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
    },
    /// Verify every module and policy ceiling inside a plate (and all bundled sub-plates).
    Verify {
        /// Plate namespace (e.g., `std`, `std/core`, `std/alloc`).
        name: String,
        /// Root directory containing plate specs (default: `specs`).
        #[arg(long, default_value = "specs")]
        specs_dir: PathBuf,
        /// Root directory containing plate `.trn` sources (default: `.`).
        #[arg(long, default_value = ".")]
        src_dir: PathBuf,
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
            specs_dir,
            src_dir,
            json,
        } => {
            let plate = load_plate(&name, &specs_dir, &src_dir).map_err(anyhow::Error::msg)?;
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
            specs_dir,
            src_dir,
            z3,
            json,
        } => {
            // First validate the plate manifest, includes, capability ceiling, and Merkle hash.
            let plate = load_plate(&name, &specs_dir, &src_dir).map_err(anyhow::Error::msg)?;
            let plate_specs = specs_dir.join(&name);
            let plate_src = src_dir.join(&name);
            let cfg = VerifyConfig {
                z3: Z3Config {
                    binary: z3,
                    ..Z3Config::default()
                },
                plate_search_roots: vec![(specs_dir, src_dir)],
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
