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
    infer_plate_search_roots, parse_spec, read_module_source, resolve_spec_module_path,
    verify_directory, verify_module_against_spec,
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
        let mut f = Vec::new();
        if mod_path.is_file() || mod_path.is_dir() {
            let m = format!(
                "interface spec '{}' must not have a companion .trn implementation ({})",
                spec.name,
                mod_path.display()
            );
            f.push(VerifyFailure::new("interface", m));
        }
        VerifyReport::empty(spec.name.clone(), "<interface>".into(), f.is_empty(), f)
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
        if let Some(ev) = &mut report.evidence {
            ev.eligible = false;
        }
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
    (cfg.smt_mode, cfg.attestations_path) = (mode, f.path(35));
    if spec_path.is_dir() {
        anyhow::ensure!(
            target.is_dir(),
            "mismatched paths: both '{}' and '{}' must be directories",
            spec_path.display(),
            target.display()
        );
        let dr = verify_directory(&spec_path, &target, &cfg).map_err(anyhow::Error::msg)?;
        if f.json() {
            println!("{}", format_vm_dir_report(&dr));
        } else {
            print_verify_dir_report(0, &dr, "", "");
        }
        anyhow::ensure!(dr.passed, "directory spec verification failed");
        return Ok(());
    }
    let report = verify_spec_file(&spec_path, &target, cfg, false).inspect_err(|e| {
        if f.json() && e.downcast_ref::<terrane::spec::SpecParseError>().is_some() {
            let (d, n) = (
                VerifyFailure::new("parse", e.to_string()),
                spec_path.display().to_string(),
            );
            let ext = json!({ "spec": n });
            println!(
                "{}",
                render_vm_json(
                    false,
                    &d.message,
                    [1, 0, 0],
                    &ext,
                    &[(&n, &d)],
                    &[(&spec_path, None)]
                )
            );
        }
    })?;
    print_single_verify_report(&spec_path, &report, f.json());
    anyhow::ensure!(report.passed, "spec verification failed");
    Ok(())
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
        let ext = json!({
            "spec": r.spec, "module": r.module, "obligations_total": r.obligations_total,
            "extremal_probes_passed": r.extremal_probes_passed, "wasm_bytes": r.wasm_bytes,
            "peak_fuel": r.peak_fuel, "peak_arena_bytes": r.peak_arena_bytes,
            "proof_telemetry": r.proof_telemetry,
        });
        let counts = [1, r.obligations_proved, r.scenarios_passed];
        println!(
            "{}",
            render_vm_json(
                r.passed,
                &msg,
                counts,
                &ext,
                &diags,
                &[(spec_path, Some(r))]
            )
        );
    } else if r.passed {
        let (m, s, op, ot, sc) = (
            &r.module,
            &r.spec,
            r.obligations_proved,
            r.obligations_total,
            r.scenarios_passed,
        );
        let (wb, pf, pa) = (r.wasm_bytes.unwrap_or(0), r.peak_fuel, r.peak_arena_bytes);
        println!(
            "verify ok: '{m}' satisfies spec '{s}' (proofs={op}/{ot}, scenarios={sc}, wasm={wb}B, peak_fuel={pf}, peak_arena={pa}B)"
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
        0 => print!("{text}"),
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
    Ok(())
}

pub(crate) fn cmd_test(f: &mut CliFields) -> Result<()> {
    let root = f.opt_path().unwrap_or_else(default_plates_root);
    let mut cfg = VerifyConfig::with_z3(f.z3_bin());
    (cfg.property_seed, cfg.attestations_path) = (f.seed(DEFAULT_VERIFY_SEED)?, f.path(35));
    cfg.plate_search_roots = match (f.path(19), default_plates_root()) {
        (Some(pd), _) => vec![pd],
        (None, d) if d.is_dir() && d != Path::new(".") => vec![d, PathBuf::from(".")],
        (None, _) => vec![PathBuf::from(".")],
    };
    let paths: Vec<PathBuf> = if root.is_file() {
        vec![root.clone()]
    } else if root.is_dir() {
        fs::read_dir(&root).with_context(|| format!("failed to read '{}'", root.display()))?;
        let rcfg = RunConfig::with_fs_root(root.clone(), true, 500_000_000);
        let rest =
            call_cli_framed("discover_test_specs", &[], &rcfg).map_err(anyhow::Error::msg)?;
        let list = TlvReader::new(&rest, "discover_test_specs").read_str_list()?;
        list.into_iter().map(|rel| root.join(rel)).collect()
    } else {
        Vec::new()
    };
    let flt = f.str(25).map(str::to_ascii_lowercase);
    let (mut results, mut specs_passed, mut tests_passed) = (Vec::new(), 0usize, 0usize);
    for path in paths {
        if let Some(sub) = &flt {
            let p_ok = path.to_string_lossy().to_ascii_lowercase().contains(sub);
            let h_ok = fs::read_to_string(&path)
                .ok()
                .and_then(|s| s.lines().next().map(str::to_ascii_lowercase))
                .is_some_and(|h| h.contains(sub));
            if !p_ok && !h_ok {
                continue;
            }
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
        let (s, e) = (if passed { "ok" } else { "FAILED" }, specs_run);
        println!("test {s}: {specs_passed}/{e} test suite(s) passed ({tests_passed} tests)");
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
    let exp_fail = spec.expect_failure.is_some();
    let sc = if exp_fail {
        usize::from(rep.passed)
    } else {
        rep.scenarios_passed
    };
    let (passed, fails) = (rep.passed, rep.failures);
    if !json_out {
        let (kind, st) = (
            if exp_fail { "expect-fail" } else { "tests" },
            if passed { "PASS" } else { "FAIL" },
        );
        println!(
            "  [{st}] {} ({kind}={sc}, proofs={}/{}, peak_fuel={}, peak_arena={}B)",
            spec.name,
            rep.obligations_proved,
            rep.obligations_total,
            rep.peak_fuel,
            rep.peak_arena_bytes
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
fn spec_sha256_digest(p: &Path, base: Option<&Path>) -> Option<(String, String)> {
    let raw = call_cli_bytes(
        "sha256_hex",
        &[WasmArg::Bytes(&fs::read(p).ok()?)],
        50_000_000,
    )
    .ok()?;
    let cwd = std::env::current_dir().ok();
    let kp = cwd
        .as_deref()
        .and_then(|c| p.strip_prefix(c).ok())
        .or_else(|| base.and_then(|b| p.strip_prefix(b).ok()))
        .unwrap_or(p);
    let s = if kp.is_absolute() {
        kp.file_name()
            .unwrap_or(kp.as_os_str())
            .to_string_lossy()
            .into_owned()
    } else {
        kp.to_string_lossy().replace('\\', "/")
    };
    Some((
        s.trim_start_matches("./").to_owned(),
        format!("sha256:{}", String::from_utf8_lossy(&raw)),
    ))
}
fn render_vm_json(
    passed: bool,
    message: &str,
    counts: [usize; 3],
    extensions: &serde_json::Value,
    diags: &[(&str, &VerifyFailure)],
    subjects: &[(&Path, Option<&VerifyReport>)],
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
    let rows: Vec<_> = subjects
        .iter()
        .filter_map(|&(p, r)| Some((p, spec_sha256_digest(p, None)?, r)))
        .collect();
    w.push_str_pairs(rows.iter().map(|(_, (k, v), _)| (k, v)));
    let ev_rows: Vec<_> = rows
        .iter()
        .filter_map(|(p, d, r)| Some((*p, d, r.and_then(|rep| rep.evidence.as_ref())?)))
        .collect();
    w.push_u32(ev_rows.len());
    for (sp_path, (sp_rel, sp_dig), ev) in ev_rows {
        w.push_u32_str(sp_rel);
        w.push_u32_str(sp_dig);
        w.push_i64(ev.cap_flags);
        w.push_u8(ev.overflow_code);
        for lim in ev.limits {
            w.push_i64(lim);
        }
        w.push_u8(u8::from(ev.eligible));
        let ci: Vec<_> = ev
            .checked_files
            .iter()
            .filter_map(|f| spec_sha256_digest(f, sp_path.parent()))
            .collect();
        w.push_str_pairs(ci.iter().map(|(k, v)| (k, v)));
        w.push_u8(0);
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
    let subs: Vec<_> = dr
        .results
        .iter()
        .map(|e| (Path::new(&e.spec_path), Some(&e.report)))
        .collect();
    let ok = dr.results.iter().filter(|e| e.report.passed).count();
    let msg = format!(
        "verified {ok}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    let ext = json!({ "policies_loaded": dr.policies_loaded, "results": dr.results });
    render_vm_json(
        dr.passed,
        &msg,
        [dr.specs_checked, proved, examples],
        &ext,
        &diags,
        &subs,
    )
}
