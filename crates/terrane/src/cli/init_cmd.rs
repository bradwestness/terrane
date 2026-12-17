//! Thin native CLI/MCP host shims for `terrane init` (`cli.wasm::init_project`) and
//! `terrane std list` / MCP `terrane_std_catalog` (`cli.wasm::list_std_catalog`).

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::EMBEDDED_STD_SPECS;
use terrane::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};

/// Least-privilege capability mask matching `plates/cli/_plate.trn.v.md` with `smt`/`wasm` disabled
/// dynamically via `smt_offline`/`wasm_exec_offline`.
const CLI_FS_CAP_MASK: u16 = 1 | 2 | 32 | 512 | 1024;

fn derive_project_slug(name_opt: Option<&str>) -> Result<(PathBuf, String)> {
    if let Some(raw) = name_opt {
        let target_dir = PathBuf::from(raw);
        let slug = target_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(raw)
            .to_owned();
        return Ok((target_dir, slug));
    }
    let cwd = std::env::current_dir().context("failed to read current working directory")?;
    let raw_leaf = cwd
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_ascii_lowercase();
    let slug: String = raw_leaf
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-').to_owned();
    let valid_slug = if trimmed
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase())
    {
        trimmed
    } else {
        "app".to_owned()
    };
    Ok((PathBuf::from("."), valid_slug))
}

fn decode_created_paths(payload: &[u8]) -> Result<Vec<String>> {
    if payload.len() < 4 {
        bail!("cli.wasm::init_project returned truncated file count");
    }
    let count = usize::try_from(u32::from_le_bytes([
        payload[0], payload[1], payload[2], payload[3],
    ]))
    .unwrap_or(0);
    let mut pos = 4usize;
    let mut paths = Vec::with_capacity(count);
    for _ in 0..count {
        let end_len = pos
            .checked_add(4)
            .context("init_project TLV offset overflow")?;
        let len_bytes = payload
            .get(pos..end_len)
            .context("init_project truncated path length")?;
        let plen = usize::try_from(u32::from_le_bytes([
            len_bytes[0],
            len_bytes[1],
            len_bytes[2],
            len_bytes[3],
        ]))
        .unwrap_or(0);
        pos = end_len;
        let end_str = pos
            .checked_add(plen)
            .context("init_project path length overflow")?;
        let slice = payload
            .get(pos..end_str)
            .context("init_project truncated path bytes")?;
        pos = end_str;
        paths.push(String::from_utf8(slice.to_vec()).context("non-UTF-8 scaffold path")?);
    }
    Ok(paths)
}

/// Project skeleton mode for `terrane init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InitMode {
    /// Single-Plate executable application (`_plate.trn.v.md` + `main.trn.v.md`).
    App,
    /// Single-Plate pure library (`_plate.trn.v.md` + `lib.trn.v.md`).
    Lib,
    /// Multi-Plate workspace (`plates/<name>/`).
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

    let run = run_wasm_args(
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
    .context("self-hosted cli.wasm::init_project failed")?;

    let raw = run
        .output_bytes
        .context("cli.wasm::init_project returned no bytes")?;
    let (&status, rest) = raw
        .split_first()
        .context("cli.wasm::init_project returned empty output")?;
    if status != 0 {
        bail!("{}", String::from_utf8_lossy(rest));
    }

    let files = decode_created_paths(rest)?;
    let mode_label = mode.as_str();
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
    if let Some(root) = candidate {
        return (Some(root), BTreeMap::new());
    }
    let mut fs_files = BTreeMap::new();
    for &(rel, body) in EMBEDDED_STD_SPECS {
        fs_files.insert(rel.to_owned(), body.as_bytes().to_vec());
    }
    (None, fs_files)
}

/// Queries the verified `std/` library catalog via self-hosted `cli.wasm::list_std_catalog`.
pub(crate) fn query_std_catalog(
    filter: &str,
    plates_dir: Option<&Path>,
    json: bool,
) -> Result<String> {
    let (fs_host_root, fs_files) = resolve_std_mount(plates_dir);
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

    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "list_std_catalog",
        &[
            WasmArg::Bytes(filter.as_bytes()),
            WasmArg::Scalar(i64::from(json)),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::list_std_catalog failed")?;

    let raw = run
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

/// Lists verified `std/` modules, signatures, and capabilities (`terrane std list`).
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
