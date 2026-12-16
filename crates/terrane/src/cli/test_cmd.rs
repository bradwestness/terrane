//! CLI handler for `terrane test [path] [--filter <substr>] [--seed <u64>] [--plates-dir <dir>] [--json]`.

use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use terrane::smt::Z3Config;
use terrane::spec::{VerifyConfig, run_test_suite};

pub(crate) fn cmd_test(
    target: Option<&Path>,
    filter: Option<&str>,
    plates_dir: Option<&Path>,
    z3: String,
    seed: u64,
    json: bool,
) -> Result<()> {
    let root = target.map_or_else(default_plates_root, Path::to_path_buf);
    let mut plate_search_roots = Vec::new();
    if let Some(pd) = plates_dir {
        plate_search_roots.push(pd.to_path_buf());
    } else {
        let def = default_plates_root();
        if def.is_dir() {
            plate_search_roots.push(def);
        }
        let cwd = PathBuf::from(".");
        if !plate_search_roots.iter().any(|p| p == &cwd) {
            plate_search_roots.push(cwd);
        }
    }

    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        property_seed: seed,
        plate_search_roots,
        ..VerifyConfig::default()
    };

    let report = run_test_suite(&root, filter, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.specs_run == 0 {
        if let Some(f) = filter {
            println!(
                "no Terrane test specs matching '{f}' under '{}'",
                root.display()
            );
        } else {
            println!("no Terrane test specs found under '{}'", root.display());
        }
    } else {
        for r in &report.results {
            let tag = if r.passed { "PASS" } else { "FAIL" };
            let kind = if r.expected_failure {
                "expect-fail"
            } else {
                "tests"
            };
            println!(
                "  [{tag}] {} ({kind}={}, proofs={}/{}, peak_fuel={}, peak_arena={}B)",
                r.spec,
                r.scenarios_passed,
                r.obligations_proved,
                r.obligations_total,
                r.peak_fuel,
                r.peak_arena_bytes
            );
            for f in &r.failures {
                println!("      [{}] {}", f.stage, f.message);
            }
        }
        if report.passed {
            println!(
                "test ok: {}/{} test suite(s) passed ({} tests)",
                report.specs_passed, report.specs_run, report.tests_passed
            );
        } else {
            println!(
                "test FAILED: {}/{} test suite(s) passed",
                report.specs_passed, report.specs_run
            );
        }
    }

    if !report.passed {
        bail!("terrane test failed");
    }
    Ok(())
}
