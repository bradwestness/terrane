//! CLI handler for `terrane openapi [target] [-o <path>]`, delegating Plate route discovery,
//! ancestor `_plate.trn.v.md` ceiling composition, and `OpenAPI` 3.1.0 JSON emission to
//! self-hosted `cli.wasm::export_openapi`.

use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{PLATE_FILENAME, resolve_plate_target};
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};

pub(crate) fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let (mode, mount_root, vfs_target, display_label) = match target {
        Some(p) if p.is_file() => {
            let (root, rel) = find_spec_mount_root(p);
            (0i64, root, rel, p.display().to_string())
        }
        _ => {
            let default_root = default_plates_root();
            let (plate_name, plates_root) =
                resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
            (1i64, plates_root, plate_name.clone(), plate_name)
        }
    };

    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_host_root: Some(mount_root.clone()),
        fs_read_only: true,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "export_openapi",
        &[
            WasmArg::Scalar(mode),
            WasmArg::Bytes(vfs_target.as_bytes()),
            WasmArg::Bytes(display_label.as_bytes()),
        ],
        OutputKind::Bytes,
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
    let mut r = TlvReader::new(rest, "export_openapi");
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
