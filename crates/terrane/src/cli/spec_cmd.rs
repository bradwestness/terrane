//! Spec, graph, WIT, `OpenAPI`, lint, test, init, std catalog, and API doc CLI handlers.

use crate::cli::plate_cmd::print_verify_dir_report;
use crate::cli::{
    CliFields, DEFAULT_VERIFY_SEED, cmd_verify_self_hosted, ensure_parent_dir, print_json,
};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::GraphStore;
use terrane::spec::{
    DirectoryVerifyReport, PLATE_FILENAME, VerifyConfig, VerifyFailure, VerifyReport,
    apply_ancestor_plate_ceilings, parse_spec, read_module_source, resolve_plate_target,
    resolve_spec_module_path, run_test_suite, verify_directory, verify_module_against_spec,
};
use terrane::wasm::tlv::{TlvReader, TlvWriter};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, call_cli_framed,
    parse_module, run_wasm_args,
};

pub(crate) fn default_plates_root() -> PathBuf {
    let plates = PathBuf::from("plates");
    if !plates.is_dir() && Path::new(PLATE_FILENAME).is_file() {
        PathBuf::from(".")
    } else {
        plates
    }
}

pub(crate) fn cmd_graph(file: &Path, json: bool) -> Result<()> {
    let m = parse_module(&read_module_source(file).map_err(anyhow::Error::msg)?)?;
    let snap = GraphStore::from_module(&m).snapshot();
    if json {
        return print_json(&snap);
    }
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
    Ok(())
}

pub(crate) fn verify_spec_file(
    spec_path: &Path,
    mod_path: &Path,
    mut cfg: VerifyConfig,
    add_parent_root: bool,
) -> Result<VerifyReport> {
    let parsed_spec = parse_spec(&crate::cli::read_file(spec_path)?)?;
    let (spec, policy_viols) = apply_ancestor_plate_ceilings(spec_path, &parsed_spec);
    let mut report = if spec.is_interface {
        let mut failures = Vec::new();
        if mod_path.is_file() || mod_path.is_dir() {
            failures.push(VerifyFailure::new(
                "interface",
                format!(
                    "interface spec '{}' must not have a companion .trn implementation ({})",
                    spec.name,
                    mod_path.display()
                ),
            ));
        }
        let ok = failures.is_empty();
        VerifyReport::empty(spec.name.clone(), "<interface>".to_owned(), ok, failures)
    } else {
        let module = parse_module(&read_module_source(mod_path).map_err(anyhow::Error::msg)?)?;
        cfg.local_source_path = Some(mod_path.to_path_buf());
        if add_parent_root
            && let Some(parent) = spec_path.parent()
            && !parent.as_os_str().is_empty()
        {
            cfg.plate_search_roots.push(parent.to_path_buf());
        }
        verify_module_against_spec(&spec, &module, &cfg)
    };
    if !policy_viols.is_empty() {
        report.passed = false;
        report.failures.extend(policy_viols);
    }
    Ok(report)
}

pub(crate) fn cmd_verify_dispatch(f: &mut CliFields) -> Result<()> {
    let mode = f.smt_mode_opt()?;
    let spec_path = f.opt_path().unwrap_or_else(default_plates_root);
    let target = f
        .opt_path()
        .unwrap_or_else(|| resolve_spec_module_path(&spec_path));
    if f.has(3) {
        return cmd_verify_self_hosted(&spec_path, &target, f, mode);
    }
    let mut cfg = VerifyConfig::with_z3(f.z3_bin());
    cfg.property_seed = f.seed(DEFAULT_VERIFY_SEED)?;
    cfg.smt_mode = mode;
    if spec_path.is_dir() {
        if !target.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be directories",
                spec_path.display(),
                target.display()
            );
        }
        let dir_report =
            verify_directory(&spec_path, &target, &cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
        if f.json() {
            println!("{}", format_verifiedmark_dir_report(&dir_report));
        } else {
            print_verify_dir_report(0, &dir_report, "", "");
        }
        if !dir_report.passed {
            bail!("directory spec verification failed");
        }
        return Ok(());
    }
    let report = match verify_spec_file(&spec_path, &target, cfg, false) {
        Ok(r) => r,
        Err(e) => {
            if f.json() && e.downcast_ref::<terrane::spec::SpecParseError>().is_some() {
                let diag = VerifyFailure::new("parse", e.to_string());
                let name = spec_path.display().to_string();
                println!(
                    "{}",
                    render_vm_json(
                        false,
                        &diag.message,
                        1,
                        0,
                        0,
                        &serde_json::json!({ "spec": name }),
                        &[(&name, &diag)]
                    )
                );
            }
            return Err(e);
        }
    };
    if f.json() {
        println!("{}", format_verifiedmark_report(&report));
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
        for fail in &report.failures {
            eprintln!("  [{}] {}", fail.stage, fail.message);
            if let Some(w) = &fail.witness {
                eprintln!("    witness: {w:?}");
            }
        }
    }
    if !report.passed {
        bail!("spec verification failed");
    }
    Ok(())
}

pub(crate) fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let (mode, mount_root, vfs_target, display_label) = match target {
        Some(p) if p.is_file() => {
            let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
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
            (0i64, mount, rel, p.display().to_string())
        }
        _ => {
            let (name, root) =
                resolve_plate_target(target, &default_plates_root()).map_err(anyhow::Error::msg)?;
            (1i64, root, name.clone(), name)
        }
    };
    let cfg = RunConfig::with_fs_root(mount_root.clone(), true, 500_000_000);
    let rest = call_cli_framed(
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
    let value: serde_json::Value = serde_json::from_slice(&rest[rest.len() - r.remaining()..])
        .context("doc_emit::emit_openapi_json produced bad JSON")?;
    let pretty = format!("{}\n", serde_json::to_string_pretty(&value)?);
    let Some(out_path) = out else {
        print!("{pretty}");
        return Ok(());
    };
    ensure_parent_dir(out_path)?;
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
    Ok(())
}

pub(crate) fn cmd_lint_dispatch(f: &mut CliFields) -> Result<()> {
    let core_only = match f.str(28).unwrap_or("wasm") {
        "core" => true,
        "wasm" => false,
        other => bail!("invalid --profile '{other}'"),
    };
    let mut roots: Vec<PathBuf> = f.pos.by_ref().map(PathBuf::from).collect();
    if roots.is_empty() {
        roots.push(PathBuf::from("plates"));
    }
    let (mut fs_files, mut fs_host_mounts) = (BTreeMap::new(), BTreeMap::new());
    let mut req = TlvWriter::with_capacity(256);
    req.push_u8(u8::from(core_only));
    req.push_u8(u8::from(f.json()));
    req.push_u32(roots.len());
    for (idx, root) in roots.iter().enumerate() {
        let disp = root.display().to_string();
        let (kind, key) = if root.is_file() {
            let k = format!("f{idx}");
            fs_files.insert(
                k.clone(),
                fs::read(root).with_context(|| format!("failed to read spec '{disp}'"))?,
            );
            (0u8, k)
        } else if root.is_dir() {
            let k = format!("r{idx}");
            fs_host_mounts.insert(k.clone(), root.clone());
            (1u8, k)
        } else {
            bail!("lint target '{disp}' does not exist");
        };
        req.push_u8(kind);
        req.push_u32_str(&key);
        req.push_u32_str(&disp);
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
    let (&status, body) = out
        .split_first()
        .context("cli.wasm::lint_specs empty output")?;
    let text = String::from_utf8_lossy(body);
    match status {
        0 => {
            print!("{text}");
            Ok(())
        }
        1 => {
            if f.json() {
                print!("{text}");
            } else {
                eprint!("{text}");
            }
            std::process::exit(1);
        }
        _ => bail!("{text}"),
    }
}

pub(crate) fn cmd_test(f: &mut CliFields) -> Result<()> {
    let root = f.opt_path().unwrap_or_else(default_plates_root);
    let plate_search_roots = f.path(19).map_or_else(
        || {
            let mut r: Vec<_> = [default_plates_root()]
                .into_iter()
                .filter(|d| d.is_dir())
                .collect();
            if !r.contains(&PathBuf::from(".")) {
                r.push(PathBuf::from("."));
            }
            r
        },
        |pd| vec![pd],
    );
    let mut cfg = VerifyConfig::with_z3(f.z3_bin());
    cfg.property_seed = f.seed(DEFAULT_VERIFY_SEED)?;
    cfg.plate_search_roots = plate_search_roots;
    let report = run_test_suite(&root, f.str(25), &cfg)?;
    if f.json() {
        print_json(&report)?;
    } else {
        for r in &report.results {
            let kind = if r.expected_failure {
                "expect-fail"
            } else {
                "tests"
            };
            println!(
                "  [{}] {} ({kind}={}, proofs={}/{}, peak_fuel={}, peak_arena={}B)",
                if r.passed { "PASS" } else { "FAIL" },
                r.spec,
                r.scenarios_passed,
                r.obligations_proved,
                r.obligations_total,
                r.peak_fuel,
                r.peak_arena_bytes
            );
            for fail in &r.failures {
                println!("    [{}] {}", fail.stage, fail.message);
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

fn render_vm_json(
    passed: bool,
    message: &str,
    specs: usize,
    proved: usize,
    examples: usize,
    extensions: &serde_json::Value,
    diags: &[(&str, &VerifyFailure)],
) -> String {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    for n in [specs, proved, examples] {
        w.push_u32(n);
    }
    w.push_u32_str(&extensions.to_string());
    w.push_u32(diags.len());
    for (spec, f) in diags {
        w.push_u32_str(&f.stage);
        w.push_u32_str(spec);
        w.push_u32_str(&f.message);
        w.push_u32(f.witness.as_ref().map_or(0, BTreeMap::len));
        for (k, v) in f.witness.iter().flatten() {
            w.push_u32_str(k);
            w.push_u32_str(v);
        }
    }
    let raw = call_cli_bytes(
        "format_verifiedmark_report_json",
        &[WasmArg::Bytes(&w.into_vec())],
        100_000_000,
    )
    .unwrap_or_else(|_| b"{}".to_vec());
    serde_json::from_slice::<serde_json::Value>(&raw)
        .and_then(|v| serde_json::to_string_pretty(&v))
        .unwrap_or_else(|_| String::from_utf8_lossy(&raw).into_owned())
}

fn format_verifiedmark_report(r: &VerifyReport) -> String {
    let msg = if r.passed {
        format!(
            "'{}' satisfies '{}' ({}/{} proofs, {} scenarios)",
            r.module, r.spec, r.obligations_proved, r.obligations_total, r.scenarios_passed
        )
    } else {
        r.failures.first().map_or_else(
            || format!("'{}' violated '{}'", r.module, r.spec),
            |f| f.message.clone(),
        )
    };
    let diags: Vec<_> = r.failures.iter().map(|f| (r.spec.as_str(), f)).collect();
    let ext = serde_json::json!({
        "spec": r.spec, "module": r.module, "obligations_total": r.obligations_total,
        "extremal_probes_passed": r.extremal_probes_passed, "wasm_bytes": r.wasm_bytes,
        "peak_fuel": r.peak_fuel, "peak_arena_bytes": r.peak_arena_bytes, "proof_telemetry": r.proof_telemetry,
    });
    render_vm_json(
        r.passed,
        &msg,
        1,
        r.obligations_proved,
        r.scenarios_passed,
        &ext,
        &diags,
    )
}

fn format_verifiedmark_dir_report(dr: &DirectoryVerifyReport) -> String {
    let (mut proved, mut examples, mut diags) = (0usize, 0usize, Vec::new());
    for e in &dr.results {
        proved += e.report.obligations_proved;
        examples += e.report.scenarios_passed;
        diags.extend(
            e.report
                .failures
                .iter()
                .map(|f| (e.report.spec.as_str(), f)),
        );
    }
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let msg = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    render_vm_json(
        dr.passed,
        &msg,
        dr.specs_checked,
        proved,
        examples,
        &serde_json::json!({ "policies_loaded": dr.policies_loaded, "results": dr.results }),
        &diags,
    )
}
