//! Portable `VerifiedMark` spec linter (`terrane lint [path...] [--profile core|wasm] [--json]`),
//! delegating discovery, linting, and report formatting to self-hosted `cli.wasm::lint_specs`.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use terrane::wasm::tlv::TlvWriter;
use terrane::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LintProfile {
    Core,
    Wasm,
}

/// Lints one or more `VerifiedMark` spec files or directories via `cli.wasm::lint_specs`.
pub(crate) fn cmd_lint(paths: &[PathBuf], profile: LintProfile, json: bool) -> Result<()> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        vec![PathBuf::from("plates")]
    } else {
        paths.to_vec()
    };
    let mut fs_files = BTreeMap::new();
    let mut fs_host_mounts = BTreeMap::new();
    let mut req = TlvWriter::with_capacity(256);
    req.push_u8(u8::from(matches!(profile, LintProfile::Core)));
    req.push_u8(u8::from(json));
    req.push_u32(roots.len());
    for (idx, root) in roots.iter().enumerate() {
        let disp = root.display().to_string();
        if root.is_file() {
            let key = format!("f{idx}");
            let bytes = fs::read(root)
                .with_context(|| format!("failed to read spec '{}'", root.display()))?;
            fs_files.insert(key.clone(), bytes);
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
