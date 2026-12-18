//! Thin native CLI/MCP host shims for `terrane init`, `terrane std list`, `terrane plate compose`,
//! and running WebAssembly Components.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::EMBEDDED_STD_SPECS;
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{
    RunConfig, TypedVal, WasmArg, call_cli_bytes, compose_components, run_component_typed,
};

const CLI_FS_CAP_MASK: u16 = 1 | 2 | 32 | 64 | 512 | 1024;

fn cli_fs_cfg(
    fs_host_root: Option<PathBuf>,
    fs_files: BTreeMap<String, Vec<u8>>,
    fs_read_only: bool,
    fuel_limit: u64,
) -> RunConfig {
    RunConfig {
        fuel_limit,
        fs_host_root,
        fs_files,
        fs_read_only,
        allowed_effects_mask: Some(CLI_FS_CAP_MASK),
        smt_offline: true,
        wasm_exec_offline: true,
        ..RunConfig::default()
    }
}

/// Project skeleton mode for `terrane init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InitMode {
    App,
    Lib,
    Workspace,
}

impl InitMode {
    const fn as_i64(self) -> i64 {
        match self {
            Self::App => 0,
            Self::Lib => 1,
            Self::Workspace => 2,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Lib => "lib",
            Self::Workspace => "workspace",
        }
    }
}

/// Scaffolds an idiomatic Terrane project via self-hosted `cli.wasm::init_project`.
pub(crate) fn cmd_init(name: Option<&str>, mode: InitMode, force: bool, json: bool) -> Result<()> {
    let (target_dir, slug) = if let Some(raw) = name {
        let dir = PathBuf::from(raw);
        let slug = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(raw)
            .to_owned();
        (dir, slug)
    } else {
        let cwd = std::env::current_dir().context("failed to read current working directory")?;
        let leaf = cwd.file_name().and_then(|s| s.to_str()).unwrap_or("app");
        let bytes = call_cli_bytes(
            "derive_project_slug",
            &[WasmArg::Bytes(leaf.as_bytes())],
            5_000_000,
        )
        .context("cli.wasm::derive_project_slug failed")?;
        (
            PathBuf::from("."),
            String::from_utf8(bytes).unwrap_or_else(|_| "app".to_owned()),
        )
    };
    if !target_dir.exists() {
        fs::create_dir_all(&target_dir)
            .with_context(|| format!("failed to create '{}'", target_dir.display()))?;
    }
    let cfg = cli_fs_cfg(Some(target_dir.clone()), BTreeMap::new(), false, 50_000_000);
    let rest = terrane::wasm::call_cli_framed(
        "init_project",
        &[
            WasmArg::Bytes(slug.as_bytes()),
            WasmArg::Scalar(mode.as_i64()),
            WasmArg::Scalar(i64::from(force)),
        ],
        &cfg,
    )
    .map_err(anyhow::Error::msg)?;
    let files = TlvReader::new(&rest, "init_project").read_str_list()?;
    if json {
        print_json(&serde_json::json!({
            "project": slug, "mode": mode.as_str(), "dir": target_dir.display().to_string(), "files": files,
        }))?;
    } else {
        println!(
            "Initialized Terrane {} '{slug}' in {} ({} files):",
            mode.as_str(),
            target_dir.display(),
            files.len()
        );
        for f in &files {
            println!("  {f}");
        }
        if target_dir == Path::new(".") {
            println!("Next: terrane verify");
        } else {
            println!("Next: cd {} && terrane verify", target_dir.display());
        }
    }
    Ok(())
}

/// Queries the verified `std/` library catalog via self-hosted `cli.wasm::list_std_catalog`.
pub(crate) fn query_std_catalog(
    filter: &str,
    plates_dir: Option<&Path>,
    json: bool,
) -> Result<String> {
    let candidate = plates_dir.map_or_else(
        || {
            let local = PathBuf::from("plates/std");
            local.is_dir().then_some(local)
        },
        |d| {
            let sub = d.join("std");
            if sub.is_dir() {
                Some(sub)
            } else if d.is_dir() {
                Some(d.to_path_buf())
            } else {
                None
            }
        },
    );
    let (fs_host_root, fs_files) = if let Some(root) = candidate {
        (Some(root), BTreeMap::new())
    } else {
        (
            None,
            EMBEDDED_STD_SPECS
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.as_bytes().to_vec()))
                .collect(),
        )
    };
    let cfg = cli_fs_cfg(fs_host_root, fs_files, true, 500_000_000);
    let rest = terrane::wasm::call_cli_framed(
        "list_std_catalog",
        &[
            WasmArg::Bytes(filter.as_bytes()),
            WasmArg::Scalar(i64::from(json)),
        ],
        &cfg,
    )
    .map_err(anyhow::Error::msg)?;
    String::from_utf8(rest).context("non-UTF-8 std catalog output")
}

pub(crate) fn cmd_std_list(
    filter: Option<&str>,
    plates_dir: Option<&Path>,
    json: bool,
) -> Result<()> {
    let out = query_std_catalog(filter.unwrap_or(""), plates_dir, json)?;
    if json {
        print_json(&serde_json::from_str::<serde_json::Value>(&out)?)?;
    } else {
        print!("{out}");
    }
    Ok(())
}

pub(crate) fn cmd_compose_plate(
    consumer: &Path,
    deps: &[String],
    out: &Path,
    json: bool,
) -> Result<()> {
    let consumer_bytes = fs::read(consumer)
        .with_context(|| format!("failed to read consumer component '{}'", consumer.display()))?;
    let mut loaded: Vec<(String, PathBuf, Vec<u8>)> = Vec::with_capacity(deps.len());
    for raw in deps {
        let Some((alias, path_str)) = raw.split_once('=') else {
            bail!("invalid --dep '{raw}': expected <alias>=<provider.wasm>");
        };
        if alias.trim().is_empty() || path_str.trim().is_empty() {
            bail!("invalid --dep '{raw}': both alias and path must be non-empty");
        }
        let p = PathBuf::from(path_str.trim());
        let bytes = fs::read(&p)
            .with_context(|| format!("failed to read provider component '{}'", p.display()))?;
        loaded.push((alias.trim().to_owned(), p, bytes));
    }
    let refs: Vec<(&str, &[u8])> = loaded
        .iter()
        .map(|(a, _, b)| (a.as_str(), b.as_slice()))
        .collect();
    let composed = compose_components(&consumer_bytes, &refs)
        .map_err(|e| anyhow::anyhow!("component composition failed: {e}"))?;
    ensure_parent_dir(out)?;
    fs::write(out, &composed)
        .with_context(|| format!("failed to write composed component '{}'", out.display()))?;
    let hash = blake3::hash(&composed).to_hex().to_string();
    if json {
        print_json(&serde_json::json!({
            "consumer": consumer.display().to_string(),
            "providers": loaded.iter().map(|(a, p, _)| format!("{a}={}", p.display())).collect::<Vec<_>>(),
            "out": out.display().to_string(), "bytes": composed.len(), "blake3": hash,
        }))?;
    } else {
        println!(
            "compose ok: {} + {} provider(s) -> {} ({} B, blake3:{})",
            consumer.display(),
            loaded.len(),
            out.display(),
            composed.len(),
            &hash[..16]
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_run_component_file(
    file: &Path,
    function: Option<&str>,
    comma_args: &str,
    trailing_args: &[String],
    seed: u64,
    fuel: Option<u64>,
    fs_root: Option<&Path>,
    fs_read_only: bool,
    release: bool,
    json: bool,
) -> Result<()> {
    let bytes = fs::read(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let raw_args = collect_cli_args(comma_args, trailing_args);
    let typed_args: Vec<TypedVal> = raw_args
        .iter()
        .map(|s| match s.as_str() {
            "true" => TypedVal::Bool(true),
            "false" => TypedVal::Bool(false),
            _ => s
                .parse::<i64>()
                .map_or_else(|_| TypedVal::Bytes(s.as_bytes().to_vec()), TypedVal::I64),
        })
        .collect();
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel.unwrap_or(1_000_000),
        release,
        fs_host_root: fs_root.map(Path::to_path_buf),
        fs_read_only,
        ..RunConfig::default()
    };
    let res = run_component_typed(&bytes, function.unwrap_or("main"), &typed_args, &cfg)?;
    if json {
        print_json(&res)?;
    } else {
        if !res.stdout.is_empty() {
            print!("{}", res.stdout);
        }
        println!(
            "result={}  fuel={}  io_log={:?}",
            res.return_val, res.fuel_consumed, res.io_log
        );
    }
    Ok(())
}

pub(crate) fn print_json(val: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(val)?);
    Ok(())
}

pub(crate) fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }
    Ok(())
}

pub(crate) fn collect_cli_args(comma_args: &str, trailing_args: &[String]) -> Vec<String> {
    if !trailing_args.is_empty() {
        trailing_args.to_vec()
    } else if !comma_args.trim().is_empty() {
        comma_args.split(',').map(|s| s.trim().to_owned()).collect()
    } else {
        Vec::new()
    }
}

pub(crate) fn format_prove_report(
    r: &terrane::smt::ProofReport,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> String {
    use std::fmt::Write as _;
    use terrane::smt::ObligationStatus;
    let st = if r.proved == r.total { "ok" } else { "FAILED" };
    let mut out = format!(
        "self-hosted prove {st}: {} ({}/{} obligations proved; vcgen={vcgen_bytes}B, fuel={fuel}, arena={arena}B)\n",
        r.module, r.proved, r.total
    );
    if let Some(t) = &r.telemetry {
        let _ = writeln!(
            out,
            "  telemetry: smt_pool={}/{} ({}%), z3_total={}ms ({} fn(s))",
            t.pool_used,
            t.pool_cap,
            t.pool_pct,
            t.total_ms,
            t.per_fn.len()
        );
        for f in t.per_fn.iter().take(5) {
            let _ = writeln!(
                out,
                "    fn {}: {}/{} proved ({}ms, max={}ms)",
                f.function, f.proved, f.obligations, f.elapsed_ms, f.max_obligation_ms
            );
        }
    }
    for ob in &r.obligations {
        let tag = match ob.status {
            ObligationStatus::Proved => "PROVED",
            ObligationStatus::Counterexample => "COUNTEREXAMPLE",
            ObligationStatus::Unknown => "UNKNOWN",
        };
        let _ = writeln!(
            out,
            "  [{tag}] {} ({}): {}",
            ob.function, ob.kind, ob.description
        );
        if let Some(ce) = &ob.counterexample {
            let _ = writeln!(out, "    counterexample: {ce:?}");
        }
    }
    out
}

fn render_vm_json(
    passed: bool,
    message: &str,
    specs: usize,
    proved: usize,
    examples: usize,
    extensions: &serde_json::Value,
    diags: &[(&str, &terrane::spec::VerifyFailure)],
) -> String {
    let mut w = terrane::wasm::tlv::TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    w.push_u32(specs);
    w.push_u32(proved);
    w.push_u32(examples);
    w.push_u32_str(&extensions.to_string());
    w.push_u32(diags.len());
    for (spec, f) in diags {
        w.push_u32_str(&f.stage);
        w.push_u32_str(spec);
        w.push_u32_str(&f.message);
        let wcnt = f.witness.as_ref().map_or(0, BTreeMap::len);
        w.push_u32(wcnt);
        if let Some(wit) = &f.witness {
            for (k, v) in wit {
                w.push_u32_str(k);
                w.push_u32_str(v);
            }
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

pub(crate) fn format_parse_error_report(
    spec_name: &str,
    diag: &terrane::spec::VerifyFailure,
) -> String {
    render_vm_json(
        false,
        &diag.message,
        1,
        0,
        0,
        &serde_json::json!({ "spec": spec_name }),
        &[(spec_name, diag)],
    )
}

pub(crate) fn format_verifiedmark_report(r: &terrane::spec::VerifyReport) -> String {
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
    let diags: Vec<(&str, &terrane::spec::VerifyFailure)> =
        r.failures.iter().map(|f| (r.spec.as_str(), f)).collect();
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

pub(crate) fn format_verifiedmark_dir_report(dr: &terrane::spec::DirectoryVerifyReport) -> String {
    let (mut proved, mut examples, mut diags) = (0usize, 0usize, Vec::new());
    for e in &dr.results {
        proved += e.report.obligations_proved;
        examples += e.report.scenarios_passed;
        for f in &e.report.failures {
            diags.push((e.report.spec.as_str(), f));
        }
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
