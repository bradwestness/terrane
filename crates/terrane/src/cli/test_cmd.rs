//! CLI handler for `terrane test [path] [--filter <substr>] [--seed <u64>] [--plates-dir <dir>] [--json]`.

use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use terrane::smt::Z3Config;
use terrane::spec::{VerifyConfig, run_test_suite};
use terrane::wasm::tlv::TlvWriter;
use terrane::wasm::{WasmArg, call_cli_bytes};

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
    } else {
        let mut w = TlvWriter::with_capacity(512);
        w.push_u8(u8::from(report.passed));
        w.push_u32(report.specs_run);
        w.push_u32(report.specs_passed);
        w.push_u32(report.tests_passed);
        w.push_u32_str(&root.display().to_string());
        w.push_u8(u8::from(filter.is_some()));
        w.push_u32_str(filter.unwrap_or(""));
        for r in &report.results {
            w.push_u8(u8::from(r.passed));
            w.push_u8(u8::from(r.expected_failure));
            w.push_u32_str(&r.spec);
            w.push_u32(r.scenarios_passed);
            w.push_u32(r.obligations_proved);
            w.push_u32(r.obligations_total);
            w.push_i64(i64::from_ne_bytes(r.peak_fuel.to_ne_bytes()));
            w.push_u32(r.peak_arena_bytes as usize);
            w.push_u32(r.failures.len());
            for f in &r.failures {
                w.push_u32_str(&f.stage);
                w.push_u32_str(&f.message);
            }
        }
        let out = call_cli_bytes(
            "format_test_suite_report",
            &[WasmArg::Bytes(&w.into_vec())],
            100_000_000,
        )?;
        print!("{}", String::from_utf8_lossy(&out));
    }

    if !report.passed {
        bail!("terrane test failed");
    }
    Ok(())
}
