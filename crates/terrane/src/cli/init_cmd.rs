//! Thin native CLI/MCP host shims for `terrane init`, `terrane std list`, `terrane plate compose`,
//! and running WebAssembly Components.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::EMBEDDED_STD_SPECS;
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, TypedVal, WasmArg, call_cli_bytes,
    compose_components, run_component_typed, run_wasm_args,
};

const CLI_FS_CAP_MASK: u16 = 1 | 2 | 32 | 64 | 512 | 1024;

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
    let (target_dir, slug) = derive_project_slug(name)?;
    if !target_dir.exists() {
        fs::create_dir_all(&target_dir)
            .with_context(|| format!("failed to create '{}'", target_dir.display()))?;
    }
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        fs_host_root: Some(target_dir.clone()),
        fs_read_only: false,
        allowed_effects_mask: Some(CLI_FS_CAP_MASK),
        smt_offline: true,
        wasm_exec_offline: true,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "init_project",
        &[
            WasmArg::Bytes(slug.as_bytes()),
            WasmArg::Scalar(mode.as_i64()),
            WasmArg::Scalar(i64::from(force)),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::init_project failed")?
    .output_bytes
    .context("cli.wasm::init_project returned no bytes")?;
    let (&status, rest) = raw
        .split_first()
        .context("cli.wasm::init_project returned empty output")?;
    if status != 0 {
        bail!("{}", String::from_utf8_lossy(rest));
    }
    let files = TlvReader::new(rest, "init_project").read_str_list()?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "project": slug,
                "mode": mode_label,
                "dir": target_dir.display().to_string(),
                "files": files,
            }))?
        );
    } else {
        println!(
            "Initialized Terrane {mode_label} '{slug}' in {} ({} files):",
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

fn resolve_std_mount(plates_dir: Option<&Path>) -> (Option<PathBuf>, BTreeMap<String, Vec<u8>>) {
    let candidate = if let Some(dir) = plates_dir {
        let sub = dir.join("std");
        if sub.is_dir() {
            Some(sub)
        } else if dir.is_dir() {
            Some(dir.to_path_buf())
        } else {
            None
        }
    } else {
        let local = PathBuf::from("plates/std");
        local.is_dir().then_some(local)
    };
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_host_root,
        fs_files,
        fs_read_only: true,
        allowed_effects_mask: Some(CLI_FS_CAP_MASK),
        smt_offline: true,
        wasm_exec_offline: true,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "list_std_catalog",
        &[
            WasmArg::Bytes(filter.as_bytes()),
            WasmArg::Scalar(i64::from(json)),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::list_std_catalog failed")?
    .output_bytes
    .context("cli.wasm::list_std_catalog returned no bytes")?;
    let (&status, rest) = raw
        .split_first()
        .context("cli.wasm::list_std_catalog returned empty output")?;
    let text = String::from_utf8(rest.to_vec()).context("non-UTF-8 std catalog output")?;
    if status != 0 {
        bail!("{text}");
    }
    Ok(text)
}

pub(crate) fn cmd_std_list(
    filter: Option<&str>,
    plates_dir: Option<&Path>,
    json: bool,
) -> Result<()> {
    let out = query_std_catalog(filter.unwrap_or(""), plates_dir, json)?;
    if json {
        let parsed: serde_json::Value = serde_json::from_str(&out)?;
        println!("{}", serde_json::to_string_pretty(&parsed)?);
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
    let provider_refs: Vec<(&str, &[u8])> = loaded
        .iter()
        .map(|(a, _, b)| (a.as_str(), b.as_slice()))
        .collect();
    let composed = compose_components(&consumer_bytes, &refs)
        .map_err(|e| anyhow::anyhow!("component composition failed: {e}"))?;
    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }
    fs::write(out, &composed)
        .with_context(|| format!("failed to write composed component '{}'", out.display()))?;
    let hash = blake3::hash(&composed).to_hex().to_string();
    if json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!(
            "compose ok: {} + {} provider(s) -> {} ({} B, blake3:{})",
            summary.consumer,
            summary.providers.len(),
            summary.out,
            summary.bytes,
            &summary.blake3[..16]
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
    let raw_args: Vec<String> = if !trailing_args.is_empty() {
        trailing_args.to_vec()
    } else if !comma_args.trim().is_empty() {
        comma_args.split(',').map(|s| s.trim().to_owned()).collect()
    } else {
        Vec::new()
    };
    let typed_args: Vec<TypedVal> = raw_args
        .iter()
        .map(|s| {
            if s == "true" {
                terrane::wasm::TypedVal::Bool(true)
            } else if s == "false" {
                terrane::wasm::TypedVal::Bool(false)
            } else if let Ok(v) = s.parse::<i64>() {
                terrane::wasm::TypedVal::I64(v)
            } else {
                terrane::wasm::TypedVal::Bytes(s.as_bytes().to_vec())
            }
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
        println!("{}", serde_json::to_string_pretty(&res)?);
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
