//! Rustdoc-style static HTML API documentation generator (`terrane doc`),
//! executed completely inside Terrane's self-hosted `plates/cli/.trn/bootstrap/cli.wasm`
//! (`cli/doc/generator` composing `std/fs/file`, `compiler/spec_parser`,
//! `compiler/plate_linker`, and `compiler/doc_emit`).

use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Summary returned after generating a static HTML API documentation site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocGenReport {
    /// Output directory where HTML & CSS files were written.
    pub out_dir: String,
    /// Number of `.trn.v.md` module specs documented.
    pub modules_documented: usize,
    /// Number of `_plate.trn.v.md` manifests indexed.
    pub plates_indexed: usize,
    /// Total exported functions documented across all modules.
    pub functions_documented: usize,
}

/// Walks `specs_dir` recursively and generates a complete, searchable Rustdoc-style
/// static HTML API documentation site in `out_dir` via self-hosted `cli.wasm::generate_docs`.
///
/// # Errors
/// Returns an error if `specs_dir` cannot be read, any spec/policy/plate fails to parse,
/// a module slug collides, or output files cannot be written to `out_dir`.
pub fn generate_api_docs(specs_dir: &Path, out_dir: &Path) -> Result<DocGenReport, String> {
    generate_api_docs_with_logo(specs_dir, out_dir, None)
}

/// Walks `specs_dir` recursively and generates a static HTML API documentation site
/// in `out_dir` with an optional brand logo copied to `<out_dir>/logo.<ext>`.
///
/// # Errors
/// Returns an error if `specs_dir` or `logo_path` cannot be read, any spec/policy/plate
/// fails to parse, a module slug collides, or output files cannot be written to `out_dir`.
pub fn generate_api_docs_with_logo(
    specs_dir: &Path,
    out_dir: &Path,
    logo_path: Option<&Path>,
) -> Result<DocGenReport, String> {
    if !specs_dir.is_dir() {
        return Err(format!(
            "failed to read directory '{}': not a directory",
            specs_dir.display()
        ));
    }

    let logo_asset = match logo_path {
        Some(path) => {
            let bytes = fs::read(path)
                .map_err(|e| format!("failed to read logo '{}': {e}", path.display()))?;
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .filter(|e| {
                    !e.is_empty() && e.len() <= 10 && e.bytes().all(|b| b.is_ascii_alphanumeric())
                })
                .unwrap_or_else(|| "png".to_owned());
            Some((format!("logo.{ext}"), bytes))
        }
        None => None,
    };
    let logo_name = logo_asset.as_ref().map_or("", |(name, _)| name.as_str());

    fs::create_dir_all(out_dir.join("modules")).map_err(|e| {
        format!(
            "failed to create '{}': {e}",
            out_dir.join("modules").display()
        )
    })?;
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        fs_host_mounts: BTreeMap::from([
            ("in".to_owned(), specs_dir.to_path_buf()),
            ("out".to_owned(), out_dir.to_path_buf()),
        ]),
        ..RunConfig::default()
    };
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "generate_docs",
        &[
            WasmArg::Bytes(b"in"),
            WasmArg::Bytes(b"out"),
            WasmArg::Bytes(version),
            WasmArg::Bytes(logo_name.as_bytes()),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted cli.wasm::generate_docs failed: {e}"))?;

    let status_bytes = run
        .output_bytes
        .ok_or_else(|| "cli.wasm::generate_docs returned no status bytes".to_owned())?;
    let (&status, payload) = status_bytes
        .split_first()
        .ok_or_else(|| "cli.wasm::generate_docs returned empty status".to_owned())?;
    if status != 0 {
        return Err(String::from_utf8_lossy(payload).into_owned());
    }
    if payload.len() < 12 {
        return Err("cli.wasm::generate_docs returned truncated summary".to_owned());
    }
    let modules_documented =
        u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
    let plates_indexed =
        u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
    let functions_documented =
        u32::from_le_bytes([payload[8], payload[9], payload[10], payload[11]]) as usize;

    if let Some((name, bytes)) = logo_asset {
        let dest = out_dir.join(&name);
        fs::write(&dest, bytes)
            .map_err(|e| format!("failed to write logo '{}': {e}", dest.display()))?;
    }

    Ok(DocGenReport {
        out_dir: out_dir.display().to_string(),
        modules_documented,
        plates_indexed,
        functions_documented,
    })
}
