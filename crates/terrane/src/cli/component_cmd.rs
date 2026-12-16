//! CLI handlers for WebAssembly Component Model composition (`terrane plate compose`)
//! and direct typed Component `.wasm` execution (`terrane run <component.wasm>`).

use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::wasm::{RunConfig, TypedVal, compose_components, run_component_typed};

#[derive(Serialize)]
struct ComposeSummary {
    consumer: String,
    providers: Vec<String>,
    out: String,
    bytes: usize,
    blake3: String,
}

/// Parses `--dep <alias>=<path>` specifications and composes `consumer` with every
/// isolated provider Component into `out`.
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
        .map(|(alias, _, bytes)| (alias.as_str(), bytes.as_slice()))
        .collect();
    let composed = compose_components(&consumer_bytes, &provider_refs)
        .map_err(|e| anyhow::anyhow!("component composition failed: {e}"))?;

    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }
    fs::write(out, &composed)
        .with_context(|| format!("failed to write composed component '{}'", out.display()))?;

    let digest = blake3::hash(&composed).to_hex().to_string();
    let summary = ComposeSummary {
        consumer: consumer.display().to_string(),
        providers: loaded
            .iter()
            .map(|(a, p, _)| format!("{a}={}", p.display()))
            .collect(),
        out: out.display().to_string(),
        bytes: composed.len(),
        blake3: digest,
    };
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

/// Executes an exported WIT function on a standalone WebAssembly Component `.wasm` binary.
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
    let fn_name = function.unwrap_or("main");
    let raw_args: Vec<String> = if !trailing_args.is_empty() {
        trailing_args.to_vec()
    } else if !comma_args.trim().is_empty() {
        comma_args.split(',').map(|s| s.trim().to_owned()).collect()
    } else {
        Vec::new()
    };
    let typed_args: Vec<TypedVal> = raw_args.iter().map(|s| parse_cli_typed_arg(s)).collect();
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel.unwrap_or(1_000_000),
        release,
        fs_host_root: fs_root.map(Path::to_path_buf),
        fs_read_only,
        ..RunConfig::default()
    };
    let res = run_component_typed(&bytes, fn_name, &typed_args, &cfg)?;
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

fn parse_cli_typed_arg(raw: &str) -> TypedVal {
    if raw == "true" {
        TypedVal::Bool(true)
    } else if raw == "false" {
        TypedVal::Bool(false)
    } else if let Ok(v) = raw.parse::<i64>() {
        TypedVal::I64(v)
    } else {
        TypedVal::Bytes(raw.as_bytes().to_vec())
    }
}
