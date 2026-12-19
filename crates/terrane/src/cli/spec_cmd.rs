//! Spec verification, graph, `OpenAPI`, lint, and test-suite CLI subcommands.

use crate::cli::plate_cmd::print_verify_dir_report;
use crate::cli::{CliFields, DEFAULT_VERIFY_SEED, default_plates_root, print_json, read_file};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    DirectoryVerifyReport, PLATE_FILENAME, VerifyConfig, VerifyFailure, VerifyReport,
    apply_ancestor_plate_ceilings, apply_policy_ceiling, collect_ancestor_bindings,
    eval_expect_failure, infer_plate_search_roots, parse_spec, read_module_source,
    resolve_spec_module_path, verify_directory, verify_module_against_spec,
};
use terrane::wasm::tlv::{TlvReader, TlvWriter};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, call_cli_framed,
    parse_module, run_wasm_args,
};

pub(crate) fn verify_spec_file(
    spec_path: &Path,
    mod_path: &Path,
    mut cfg: VerifyConfig,
    add_parent_root: bool,
) -> Result<VerifyReport> {
    let (spec, policy_viols) =
        apply_ancestor_plate_ceilings(spec_path, &parse_spec(&read_file(spec_path)?)?);
    let mut report = if spec.is_interface {
        let failures = (mod_path.is_file() || mod_path.is_dir())
            .then(|| {
                let m = format!(
                    "interface spec '{}' must not have a companion .trn implementation ({})",
                    spec.name,
                    mod_path.display()
                );
                VerifyFailure::new("interface", m)
            })
            .into_iter()
            .collect::<Vec<_>>();
        VerifyReport::empty(
            spec.name.clone(),
            "<interface>".to_owned(),
            failures.is_empty(),
            failures,
        )
    } else {
        let module = parse_module(&read_module_source(mod_path).map_err(anyhow::Error::msg)?)?;
        cfg.local_source_path = Some(mod_path.to_path_buf());
        cfg.spec_path = Some(spec_path.to_path_buf());
        if add_parent_root && let Some(p) = spec_path.parent().filter(|p| !p.as_os_str().is_empty())
        {
            cfg.plate_search_roots.push(p.to_path_buf());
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
        return crate::cli::cmd_verify_self_hosted(&spec_path, &target, f, mode);
    }
    let mut cfg = VerifyConfig::with_z3(f.z3_bin());
    cfg.property_seed = f.seed(DEFAULT_VERIFY_SEED)?;
    cfg.smt_mode = mode;
    cfg.attestations_path = f.path(35);
    if spec_path.is_dir() {
        if !target.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be directories",
                spec_path.display(),
                target.display()
            );
        }
        let dr = verify_directory(&spec_path, &target, &cfg).map_err(anyhow::Error::msg)?;
        if f.json() {
            println!("{}", format_vm_dir_report(&dr));
        } else {
            print_verify_dir_report(0, &dr, "", "");
        }
        return dr
            .passed
            .then_some(())
            .ok_or_else(|| anyhow::anyhow!("directory spec verification failed"));
    }
    let report = verify_spec_file(&spec_path, &target, cfg, false).inspect_err(|e| {
        if f.json() && e.downcast_ref::<terrane::spec::SpecParseError>().is_some() {
            let (d, n) = (
                VerifyFailure::new("parse", e.to_string()),
                spec_path.display().to_string(),
            );
            let dg = spec_sha256_digests(&[spec_path.as_path()]);
            let js = render_vm_json(
                false,
                &d.message,
                [1, 0, 0],
                &json!({ "spec": n }),
                &[(&n, &d)],
                &dg,
            );
            println!("{js}");
        }
    })?;
    print_single_verify_report(&spec_path, &report, f.json());
    report
        .passed
        .then_some(())
        .ok_or_else(|| anyhow::anyhow!("spec verification failed"))
}

fn print_single_verify_report(spec_path: &Path, r: &VerifyReport, json_out: bool) {
    if json_out {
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
        let dg = spec_sha256_digests(&[spec_path]);
        let ext = json!({
            "spec": r.spec, "module": r.module, "obligations_total": r.obligations_total,
            "extremal_probes_passed": r.extremal_probes_passed, "wasm_bytes": r.wasm_bytes,
            "peak_fuel": r.peak_fuel, "peak_arena_bytes": r.peak_arena_bytes,
            "proof_telemetry": r.proof_telemetry,
        });
        let js = render_vm_json(
            r.passed,
            &msg,
            [1, r.obligations_proved, r.scenarios_passed],
            &ext,
            &diags,
            &dg,
        );
        println!("{js}");
    } else if r.passed {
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
        for fail in &r.failures {
            eprintln!("  [{}] {}", fail.stage, fail.message);
            if let Some(w) = &fail.witness {
                eprintln!("    witness: {w:?}");
            }
        }
    }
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
    let mut fs_files = BTreeMap::new();
    let mut fs_host_mounts = BTreeMap::new();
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
    let mut cfg = VerifyConfig::with_z3(f.z3_bin());
    cfg.property_seed = f.seed(DEFAULT_VERIFY_SEED)?;
    cfg.attestations_path = f.path(35);
    cfg.plate_search_roots = f.path(19).map_or_else(
        || {
            let d = default_plates_root();
            if d.is_dir() && d != Path::new(".") {
                vec![d, PathBuf::from(".")]
            } else {
                vec![PathBuf::from(".")]
            }
        },
        |pd| vec![pd],
    );
    let paths: Vec<PathBuf> = if root.is_file() {
        vec![root.clone()]
    } else if root.is_dir() {
        let _ = fs::read_dir(&root)
            .with_context(|| format!("failed to read directory '{}'", root.display()))?;
        let rcfg = RunConfig::with_fs_root(root.clone(), true, 500_000_000);
        let rest =
            call_cli_framed("discover_test_specs", &[], &rcfg).map_err(anyhow::Error::msg)?;
        TlvReader::new(&rest, "discover_test_specs")
            .read_str_list()?
            .into_iter()
            .map(|rel| root.join(rel))
            .collect()
    } else {
        Vec::new()
    };
    let flt = f.str(25).map(str::to_ascii_lowercase);
    let (mut results, mut specs_passed, mut tests_passed) = (Vec::new(), 0usize, 0usize);
    for path in paths {
        if let Some(sub) = &flt
            && !path
                .display()
                .to_string()
                .to_ascii_lowercase()
                .contains(sub)
            && !fs::read_to_string(&path)
                .ok()
                .and_then(|s| s.lines().next().map(str::to_ascii_lowercase))
                .is_some_and(|h| h.contains(sub))
        {
            continue;
        }
        let (entry, ok, sc) = run_one_test_spec(&path, &cfg, f.json())?;
        if ok {
            specs_passed += 1;
            tests_passed += sc;
        }
        results.push(entry);
    }
    let specs_run = results.len();
    let passed = specs_run > 0 && specs_passed == specs_run;
    if f.json() {
        print_json(&json!({
            "passed": passed, "specs_run": specs_run, "specs_passed": specs_passed,
            "tests_passed": tests_passed, "results": results,
        }))?;
    } else {
        let st = if passed { "ok" } else { "FAILED" };
        println!(
            "test {st}: {specs_passed}/{specs_run} test suite(s) passed ({tests_passed} tests)"
        );
    }
    anyhow::ensure!(passed, "terrane test failed");
    Ok(())
}

fn run_one_test_spec(
    path: &Path,
    cfg: &VerifyConfig,
    json_out: bool,
) -> Result<(serde_json::Value, bool, usize)> {
    let read_s = |p: &Path| {
        parse_spec(&read_file(p)?).with_context(|| format!("failed to parse '{}'", p.display()))
    };
    let mut spec = read_s(path)?;
    let mut pol_fails = Vec::new();
    if let Some(lp) = path
        .parent()
        .map(|d| d.join(PLATE_FILENAME))
        .filter(|p| p.is_file())
    {
        (spec, pol_fails) = apply_policy_ceiling(&read_s(&lp)?, &lp.display().to_string(), &spec);
    }
    let had_pol = !pol_fails.is_empty();
    let rep = if had_pol {
        VerifyReport::empty(spec.name.clone(), spec.name.clone(), false, pol_fails)
    } else {
        if spec.expect_failure.is_none() {
            spec.enable_auto_test_exports();
        }
        collect_ancestor_bindings(path, &mut spec.bindings);
        let mp = resolve_spec_module_path(path);
        let m = parse_module(&read_module_source(&mp).map_err(anyhow::Error::msg)?)
            .with_context(|| format!("failed to parse test module '{}'", mp.display()))?;
        let mut ecfg = cfg.clone();
        ecfg.local_source_path = Some(mp);
        ecfg.spec_path = Some(path.to_path_buf());
        ecfg.plate_search_roots = infer_plate_search_roots(path, &cfg.plate_search_roots);
        if let Some(d) = path.parent()
            && !ecfg.plate_search_roots.iter().any(|r| r == d)
        {
            ecfg.plate_search_roots.push(d.to_path_buf());
        }
        verify_module_against_spec(&spec, &m, &ecfg)
    };
    let (passed, exp_fail, sc, fails) = match &spec.expect_failure {
        Some(exp) if !had_pol => {
            let (m, fl) = eval_expect_failure(exp, &rep);
            (m, true, usize::from(m), fl)
        }
        Some(_) => (false, true, 0, rep.failures),
        None => (rep.passed, false, rep.scenarios_passed, rep.failures),
    };
    if !json_out {
        let (kind, st) = (
            if exp_fail { "expect-fail" } else { "tests" },
            if passed { "PASS" } else { "FAIL" },
        );
        let (nm, pr, tot, pf, pa) = (
            &spec.name,
            rep.obligations_proved,
            rep.obligations_total,
            rep.peak_fuel,
            rep.peak_arena_bytes,
        );
        println!(
            "  [{st}] {nm} ({kind}={sc}, proofs={pr}/{tot}, peak_fuel={pf}, peak_arena={pa}B)"
        );
        for fl in &fails {
            println!("    [{}] {}", fl.stage, fl.message);
        }
    }
    Ok((
        json!({
            "spec_path": path.display().to_string(), "spec": spec.name, "passed": passed,
            "expected_failure": exp_fail, "obligations_proved": rep.obligations_proved,
            "obligations_total": rep.obligations_total, "scenarios_passed": sc,
            "peak_fuel": rep.peak_fuel, "peak_arena_bytes": rep.peak_arena_bytes, "failures": fails,
        }),
        passed,
        sc,
    ))
}

fn spec_sha256_digests(paths: &[&Path]) -> Vec<(String, String)> {
    let cwd = std::env::current_dir().ok();
    paths
        .iter()
        .filter_map(|p| {
            let hex = call_cli_bytes(
                "sha256_hex",
                &[WasmArg::Bytes(&fs::read(p).ok()?)],
                50_000_000,
            )
            .ok()?;
            let kp = cwd
                .as_deref()
                .and_then(|c| p.strip_prefix(c).ok())
                .unwrap_or(p);
            let raw_key = if kp.is_absolute() {
                kp.file_name()
                    .unwrap_or(kp.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            } else {
                kp.to_string_lossy().replace('\\', "/")
            };
            let key = raw_key.trim_start_matches("./");
            Some((
                key.to_owned(),
                format!("sha256:{}", String::from_utf8_lossy(&hex)),
            ))
        })
        .collect()
}
fn render_vm_json(
    passed: bool,
    message: &str,
    counts: [usize; 3],
    extensions: &serde_json::Value,
    diags: &[(&str, &VerifyFailure)],
    digests: &[(String, String)],
) -> String {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    for n in counts {
        w.push_u32(n);
    }
    w.push_u32_str(&extensions.to_string());
    w.push_u32(diags.len());
    for (spec, f) in diags {
        for s in [f.stage.as_str(), *spec, f.message.as_str()] {
            w.push_u32_str(s);
        }
        match &f.witness {
            Some(wit) => w.push_str_pairs(wit.iter()),
            None => w.push_u32(0),
        }
    }
    w.push_str_pairs(digests.iter().map(|(k, v)| (k, v)));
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
fn format_vm_dir_report(dr: &DirectoryVerifyReport) -> String {
    let proved: usize = dr.results.iter().map(|e| e.report.obligations_proved).sum();
    let examples: usize = dr.results.iter().map(|e| e.report.scenarios_passed).sum();
    let diags: Vec<_> = dr
        .results
        .iter()
        .flat_map(|e| {
            e.report
                .failures
                .iter()
                .map(|f| (e.report.spec.as_str(), f))
        })
        .collect();
    let paths: Vec<&Path> = dr.results.iter().map(|e| Path::new(&e.spec_path)).collect();
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let msg = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    render_vm_json(
        dr.passed,
        &msg,
        [dr.specs_checked, proved, examples],
        &json!({ "policies_loaded": dr.policies_loaded, "results": dr.results }),
        &diags,
        &spec_sha256_digests(&paths),
    )
}
