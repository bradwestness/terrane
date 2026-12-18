//! Spec, graph, WIT, `OpenAPI`, lint, test, and API documentation CLI command handlers.

use crate::cli::cli_workspace::{
    format_parse_error_report, format_verifiedmark_dir_report, format_verifiedmark_report,
    print_verify_dir_report,
};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::{GraphStore, Module};
use terrane::smt::Z3Config;
use terrane::spec::{
    PLATE_FILENAME, VerifyConfig, VerifyFailure, VerifyReport, apply_ancestor_plate_ceilings,
    generate_api_docs_with_logo, parse_spec, read_module_source, resolve_plate_target,
    resolve_spec_module_path, run_test_suite, verify_directory, verify_module_against_spec,
};
use terrane::wasm::tlv::{TlvReader, TlvWriter};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, SmtMode, WasmArg, export_wit_self_hosted,
    parse_module, run_wasm_args,
};

fn load_module(path: &Path) -> Result<Module> {
    parse_module(&read_module_source(path).map_err(anyhow::Error::msg)?)
        .map_err(anyhow::Error::from)
}

pub(crate) fn default_plates_root() -> PathBuf {
    let plates = PathBuf::from("plates");
    if plates.is_dir() {
        plates
    } else if Path::new(PLATE_FILENAME).is_file() {
        PathBuf::from(".")
    } else {
        plates
    }
}

pub(crate) fn resolve_trn_companion(spec: &Path) -> PathBuf {
    resolve_spec_module_path(spec)
}

pub(crate) fn cmd_graph(file: &Path, json: bool) -> Result<()> {
    let snap = GraphStore::from_module(&load_module(file)?).snapshot();
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
    } else {
        println!("module {}\nroot   blake3:{}", snap.module, snap.root_hash.0);
        for n in &snap.nodes {
            println!(
                "  {}  {}  eff=[{}]  contracts={}  callees={:?}",
                &n.hash.0[..n.hash.0.len().min(12)],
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
    if spec_path.is_dir() {
        if !file.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be directories",
                spec_path.display(),
                file.display()
            );
        }
        let dir_report =
            verify_directory(spec_path, file, &cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
        if json {
            println!("{}", format_verifiedmark_dir_report(&dir_report));
        } else {
            print_verify_dir_report(0, &dir_report, "", "");
        }
        if !dir_report.passed {
            bail!("directory spec verification failed");
        }
        return Ok(());
    }
    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let parsed_spec = match parse_spec(&spec_src) {
        Ok(s) => s,
        Err(e) => {
            if json {
                let diag = VerifyFailure::new("parse", e.to_string());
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
        let mut failures = Vec::new();
        if file.is_file() || file.is_dir() {
            failures.push(VerifyFailure::new(
                "interface",
                format!(
                    "interface spec '{}' must not have a companion .trn implementation ({})",
                    spec.name,
                    file.display()
                ),
            ));
        }
        let ok = failures.is_empty();
        VerifyReport::empty(spec.name.clone(), "<interface>".to_owned(), ok, failures)
    } else {
        let module = load_module(file)?;
        let mut single_cfg = cfg;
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
        print_verify_outcome(&report);
    }
    if !report.passed {
        bail!("spec verification failed");
    }
    Ok(())
}

fn print_verify_outcome(r: &VerifyReport) {
    if r.passed {
        println!(
            "verify ok: '{}' satisfies spec '{}' (proofs={}/{}, scenarios={}, wasm={}B, peak_fuel={}, peak_arena={}B)",
            r.module,
            r.spec,
            r.obligations_proved,
            r.obligations_total,
            r.scenarios_passed,
            r.wasm_bytes.unwrap_or(0),
            r.peak_fuel,
            r.peak_arena_bytes
        );
    } else {
        eprintln!(
            "verify FAILED: '{}' violated spec '{}' ({} failure(s))",
            r.module,
            r.spec,
            r.failures.len()
        );
        for f in &r.failures {
            eprintln!("  [{}] {}", f.stage, f.message);
            if let Some(w) = &f.witness {
                eprintln!("    witness: {w:?}");
            }
        }
    }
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
            "doc ok: generated API docs for {} module(s), {} plate(s), {} function(s) -> {}",
            report.modules_documented,
            report.plates_indexed,
            report.functions_documented,
            report.out_dir
        );
    }
    Ok(())
}

pub(crate) fn parse_i64_args(raw: &str) -> Result<Vec<i64>> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<i64>()
                .map_err(|_| anyhow::anyhow!("invalid integer argument '{s}'"))
        })
        .collect()
}

pub(crate) fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let (mode, mount_root, vfs_target, display_label) = match target {
        Some(p) if p.is_file() => {
            let (root, rel) = find_spec_mount_root(p);
            (0i64, root, rel, p.display().to_string())
        }
        _ => {
            let (name, root) =
                resolve_plate_target(target, &default_plates_root()).map_err(anyhow::Error::msg)?;
            (1i64, root, name.clone(), name)
        }
    };
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_host_root: Some(mount_root.clone()),
        fs_read_only: true,
        ..RunConfig::default()
    };
    let rest = terrane::wasm::call_cli_framed(
        "export_openapi",
        &[
            WasmArg::Scalar(mode),
            WasmArg::Bytes(vfs_target.as_bytes()),
            WasmArg::Bytes(display_label.as_bytes()),
        ],
        &cfg,
    )
    .map_err(anyhow::Error::msg)?;
    let mut r = TlvReader::new(&rest, "export_openapi");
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
        if anc.join(PLATE_FILENAME).is_file() {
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
    let (mut fs_files, mut fs_host_mounts) = (BTreeMap::new(), BTreeMap::new());
    let mut req = TlvWriter::with_capacity(256);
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
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_files,
        fs_host_mounts,
        fs_read_only: true,
        ..RunConfig::default()
    };
    let out = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "lint_specs",
        &[WasmArg::Bytes(&req.into_vec())],
        OutputKind::Bytes,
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
        if !plate_search_roots.iter().any(|p| p == Path::new(".")) {
            plate_search_roots.push(PathBuf::from("."));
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
        for r in &report.results {
            let tag = if r.passed { "PASS" } else { "FAIL" };
            let kind = if r.expected_failure {
                format!("expect-fail={}", r.scenarios_passed)
            } else {
                format!("tests={}", r.scenarios_passed)
            };
            println!(
                "  [{tag}] {} ({kind}, proofs={}/{}, peak_fuel={}, peak_arena={}B)",
                r.spec, r.obligations_proved, r.obligations_total, r.peak_fuel, r.peak_arena_bytes
            );
            for f in &r.failures {
                println!("    [{}] {}", f.stage, f.message);
            }
        }
        println!(
            "test {}: {}/{} test suite(s) passed ({} tests)",
            if report.passed { "ok" } else { "FAILED" },
            report.specs_passed,
            report.specs_run,
            report.tests_passed
        );
    }
    if !report.passed {
        bail!("terrane test failed");
    }
    Ok(())
}
