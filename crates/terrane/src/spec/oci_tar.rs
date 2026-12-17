//! Self-hosted POSIX USTAR `.tar` bundler and hardened extractor bridge backed by
//! `cli/oci/tar` inside `plates/cli/.trn/bootstrap/cli.wasm`.

use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes, run_wasm_with_raw_args,
};
use std::collections::BTreeMap;
use std::path::Path;

fn decode_status_bytes(out: &[u8], label: &str) -> Result<Vec<u8>, String> {
    match out.first().copied() {
        Some(0) => Ok(out[1..].to_vec()),
        Some(_) => Err(String::from_utf8_lossy(&out[1..]).into_owned()),
        None => Err(format!("cli.wasm::{label} returned empty response")),
    }
}

/// Packs all canonical Terrane Plate files (`_plate.trn.v.md`, `*.trn.v.md`, and `.trn/*.trn`)
/// inside `plate_dir` into a deterministic, bit-reproducible POSIX USTAR `.tar` archive.
pub fn pack_plate_tar(plate_dir: &Path) -> Result<Vec<u8>, String> {
    if !plate_dir.is_dir() {
        return Err(format!(
            "plate directory '{}' does not exist",
            plate_dir.display()
        ));
    }
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        fs_host_root: Some(plate_dir.to_path_buf()),
        fs_read_only: true,
        fs_max_file_bytes: 32 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_with_raw_args(
        BOOTSTRAP_CLI_WASM,
        "oci_pack_plate_tar",
        &[],
        &[],
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_pack_plate_tar failed: {e}"))?;
    decode_status_bytes(&run.output_bytes.unwrap_or_default(), "oci_pack_plate_tar")
}

/// Encodes `files` (sorted POSIX relative paths -> bytes) as a deterministic POSIX USTAR archive.
pub fn encode_ustar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32(files.len());
    for (rel, data) in files {
        w.push_u32_str(rel);
        w.push_u32_bytes(data);
    }
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "oci_encode_ustar",
        &w.into_vec(),
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_encode_ustar failed: {e}"))?;
    decode_status_bytes(&run.output_bytes.unwrap_or_default(), "oci_encode_ustar")
}

/// Validates and extracts a POSIX USTAR `.tar` archive into `dst_dir`, strictly rejecting
/// path traversal, symlinks/hardlinks/devices, bad checksums, and oversized payloads.
pub fn unpack_plate_tar(tar_bytes: &[u8], dst_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("failed to create '{}': {e}", dst_dir.display()))?;
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        fs_host_root: Some(dst_dir.to_path_buf()),
        fs_read_only: false,
        fs_max_file_bytes: 32 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "oci_unpack_plate_tar",
        tar_bytes,
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_unpack_plate_tar failed: {e}"))?;
    let payload = decode_status_bytes(
        &run.output_bytes.unwrap_or_default(),
        "oci_unpack_plate_tar",
    )?;
    let mut r = TlvReader::new(&payload, "oci_unpack_plate_tar");
    let count = r.read_u32().map_err(|e| e.to_string())?;
    let mut paths = Vec::with_capacity(count);
    for _ in 0..count {
        paths.push(r.read_str().map_err(|e| e.to_string())?);
    }
    paths.sort();
    Ok(paths)
}

/// Strictly validates a POSIX relative path inside a Plate archive.
pub fn validate_rel_path(rel: &str) -> Result<(), String> {
    let cfg = RunConfig {
        fuel_limit: 1_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "oci_validate_rel_path",
        rel.as_bytes(),
        &[],
        OutputKind::Scalar,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_validate_rel_path failed: {e}"))?;
    if run.return_i64 == 1 {
        Ok(())
    } else {
        Err(format!("unsafe archive path '{rel}'"))
    }
}
