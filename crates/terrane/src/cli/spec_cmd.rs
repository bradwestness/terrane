//! Spec, graph, WIT, and API documentation CLI command handlers (`graph`, `verify`, `wit`, `doc`).

use crate::cli::cli_workspace::{
    format_doc_summary_wasm, format_graph_snapshot_wasm, format_verify_dir_report_wasm,
    format_verify_summary_wasm, parse_i64_csv_wasm,
};
use crate::cli::cli_workspace::{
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
    let src = terrane::spec::read_module_source(path).map_err(anyhow::Error::msg)?;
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

/// Resolves the companion `.trn` file, multi-file `.trn/<name>/` directory, or plate directory.
pub(crate) fn resolve_trn_companion(spec: &Path) -> PathBuf {
    terrane::spec::resolve_spec_module_path(spec)
}

pub(crate) fn cmd_graph(file: &Path, json: bool) -> Result<()> {
    let module = load_module(file)?;
    let store = GraphStore::from_module(&module);
    let snap = store.snapshot();
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
    } else {
        print!("{}", format_graph_snapshot_wasm(&snap)?);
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
    if spec_path.is_dir() {
        if !file.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be directories",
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
                    format_parse_error_report(&spec_path.display().to_string(), &diag)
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
        let mut single_cfg = cfg.clone();
        single_cfg.local_source_path = Some(file.to_path_buf());
        verify_module_against_spec(&spec, &module, &single_cfg)
    };
    if !policy_viols.is_empty() {
        report.passed = false;
        report.failures.extend(policy_viols);
    }
    if json {
        println!("{}", format_verifiedmark_report(&report));
    } else {
        let summary = format_verify_summary_wasm(
            report.passed,
            &report.module,
            &report.spec,
            report.obligations_proved,
            report.obligations_total,
            report.scenarios_passed,
            report.wasm_bytes.unwrap_or(0),
            report.peak_fuel,
            report.peak_arena_bytes,
        )?;
        if report.passed {
            println!("{summary}");
        } else {
            eprintln!("{summary} ({} failure(s))", report.failures.len());
            for f in &report.failures {
                eprintln!("  [{}] {}", f.stage, f.message);
                if let Some(w) = &f.witness {
                    eprintln!("    witness: {w:?}");
                }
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
    if file.is_file() || file.is_dir() {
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
    let passed = failures.is_empty();
    terrane::spec::VerifyReport::empty(
        spec.name.clone(),
        "<interface>".to_owned(),
        passed,
        failures,
    )
}

fn cmd_verify_dir(specs_dir: &Path, src_dir: &Path, json: bool, cfg: &VerifyConfig) -> Result<()> {
    let dir_report =
        verify_directory(specs_dir, src_dir, cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
    if json {
        println!("{}", format_verifiedmark_dir_report(&dir_report));
    } else {
        let (out, err) = format_verify_dir_report_wasm(0, &dir_report, "", "")?;
        print!("{out}");
        eprint!("{err}");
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

pub(crate) fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let (mode, mount_root, vfs_target, display_label) = match target {
        Some(p) if p.is_file() => {
            let (root, rel) = find_spec_mount_root(p);
            (0i64, root, rel, p.display().to_string())
        }
        _ => {
            let default_root = default_plates_root();
            let (plate_name, plates_root) =
                terrane::spec::resolve_plate_target(target, &default_root)
                    .map_err(anyhow::Error::msg)?;
            (1i64, plates_root, plate_name.clone(), plate_name)
        }
    };
    let cfg = terrane::wasm::RunConfig {
        fuel_limit: 500_000_000,
        fs_host_root: Some(mount_root.clone()),
        fs_read_only: true,
        ..terrane::wasm::RunConfig::default()
    };
    let raw = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_CLI_WASM,
        "export_openapi",
        &[
            terrane::wasm::WasmArg::Scalar(mode),
            terrane::wasm::WasmArg::Bytes(vfs_target.as_bytes()),
            terrane::wasm::WasmArg::Bytes(display_label.as_bytes()),
        ],
        terrane::wasm::OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::export_openapi failed")?
    .output_bytes
    .unwrap_or_default();
    let Some((&status, rest)) = raw.split_first() else {
        bail!("cli.wasm::export_openapi returned empty output");
    };
    if status != 0 {
        bail!("{}", String::from_utf8_lossy(rest));
    }
    let mut r = terrane::wasm::tlv::TlvReader::new(rest, "export_openapi");
    let spec_rel = r.read_str()?;
    let compact = std::str::from_utf8(&rest[rest.len() - r.remaining()..])
        .context("cli.wasm::export_openapi produced invalid UTF-8")?;
    let value: serde_json::Value =
        serde_json::from_str(compact).context("doc_emit::emit_openapi_json produced bad JSON")?;
    let pretty = format!("{}\n", serde_json::to_string_pretty(&value)?);
    if let Some(out_path) = out {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create '{}'", parent.display()))?;
        }
        fs::write(out_path, &pretty)
            .with_context(|| format!("failed to write '{}'", out_path.display()))?;
        let shown = if mode == 0 {
            display_label
        } else {
            mount_root.join(&spec_rel).display().to_string()
        };
        println!(
            "openapi ok: exported OpenAPI 3.1 from '{shown}' -> {} ({} bytes)",
            out_path.display(),
            pretty.len()
        );
    } else {
        print!("{pretty}");
    }
    Ok(())
}

fn find_spec_mount_root(spec_path: &Path) -> (PathBuf, String) {
    let abs = fs::canonicalize(spec_path).unwrap_or_else(|_| spec_path.to_path_buf());
    let mut mount = abs.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    for anc in abs.ancestors().skip(1) {
        if anc.join(terrane::spec::PLATE_FILENAME).is_file() {
            mount = anc.to_path_buf();
        }
        if matches!(
            anc.file_name().and_then(|n| n.to_str()),
            Some("plates" | "specs")
        ) {
            mount = anc.to_path_buf();
            break;
        }
    }
    let rel = abs
        .strip_prefix(&mount)
        .unwrap_or(&abs)
        .to_string_lossy()
        .replace('\\', "/");
    (mount, rel)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LintProfile {
    Core,
    Wasm,
}

pub(crate) fn cmd_lint(paths: &[PathBuf], profile: LintProfile, json: bool) -> Result<()> {
    let roots = if paths.is_empty() {
        vec![PathBuf::from("plates")]
    } else {
        paths.to_vec()
    };
    let (mut fs_files, mut fs_host_mounts) = (
        std::collections::BTreeMap::new(),
        std::collections::BTreeMap::new(),
    );
    let mut req = terrane::wasm::tlv::TlvWriter::with_capacity(256);
    req.push_u8(u8::from(matches!(profile, LintProfile::Core)));
    req.push_u8(u8::from(json));
    req.push_u32(roots.len());
    for (idx, root) in roots.iter().enumerate() {
        let disp = root.display().to_string();
        if root.is_file() {
            let key = format!("f{idx}");
            fs_files.insert(
                key.clone(),
                fs::read(root)
                    .with_context(|| format!("failed to read spec '{}'", root.display()))?,
            );
            req.push_u8(0);
            req.push_u32_str(&key);
            req.push_u32_str(&disp);
        } else if root.is_dir() {
            let key = format!("r{idx}");
            fs_host_mounts.insert(key.clone(), root.clone());
            req.push_u8(1);
            req.push_u32_str(&key);
            req.push_u32_str(&disp);
        } else {
            bail!("lint target '{}' does not exist", root.display());
        }
    }
    let cfg = terrane::wasm::RunConfig {
        fuel_limit: 500_000_000,
        fs_files,
        fs_host_mounts,
        fs_read_only: true,
        ..terrane::wasm::RunConfig::default()
    };
    let out = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_CLI_WASM,
        "lint_specs",
        &[terrane::wasm::WasmArg::Bytes(&req.into_vec())],
        terrane::wasm::OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::lint_specs failed")?
    .output_bytes
    .unwrap_or_default();
    let Some((&status, body)) = out.split_first() else {
        bail!("cli.wasm::lint_specs returned empty output");
    };
    let text = String::from_utf8_lossy(body);
    match status {
        0 => {
            print!("{text}");
            Ok(())
        }
        1 => {
            if json {
                print!("{text}");
            } else {
                eprint!("{text}");
            }
            std::process::exit(1);
        }
        _ => bail!("{text}"),
    }
}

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
    let report = terrane::spec::run_test_suite(&root, filter, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let mut w = terrane::wasm::tlv::TlvWriter::with_capacity(512);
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
        let out = terrane::wasm::call_cli_bytes(
            "format_test_suite_report",
            &[terrane::wasm::WasmArg::Bytes(&w.into_vec())],
            100_000_000,
        )?;
        print!("{}", String::from_utf8_lossy(&out));
    }
    if !report.passed {
        bail!("terrane test failed");
    }
    Ok(())
}
