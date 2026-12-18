//! OCI Distribution Spec v1.1 push & pull workflows for BLAKE3-pinned Terrane Plates
//! (`ghcr.io` / `wkg`-compatible OCI artifacts carrying `application/vnd.terrane.plate.v1+tar`
//! and optional `application/vnd.wasm.component.v1+wasm` layers).

use crate::spec::executable::build_executable_plate;
use crate::spec::oci_http::oci_request;
pub use crate::spec::oci_ref::{
    MEDIA_TYPE_OCI_MANIFEST, MEDIA_TYPE_PLATE_CONFIG, MEDIA_TYPE_PLATE_TAR,
    MEDIA_TYPE_WASM_COMPONENT, OciPullResult, OciPushResult, OciRef, default_oci_cache_dir,
    default_oci_plates_root, resolve_oci_token,
};
use crate::spec::oci_sha256::sha256_digest;
use crate::spec::oci_tar::{pack_plate_tar, unpack_plate_tar};
use crate::spec::plate_plan::inspect_plate;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{WasmArg, call_cli_bytes, emit_component, is_wasm_component};
use std::fs;
use std::path::{Path, PathBuf};
use wasmparser::{Validator, WasmFeatures};

const OCI_CODEC_FUEL: u64 = 200_000_000;

struct ParsedManifest {
    manifest_digest: String,
    plate_name: String,
    tar_digest: String,
    comp_digest: Option<String>,
    annotated_blake3: Option<String>,
}

/// Packs, verifies, and pushes a standalone Terrane Plate (and optional WebAssembly Component)
/// to an OCI Distribution Spec v1.1 registry.
pub fn push_plate_oci(
    plate_name: &str,
    plates_root: &Path,
    search_roots: &[PathBuf],
    oci_ref: &OciRef,
    include_component: bool,
    auth_token: Option<&str>,
) -> Result<OciPushResult, String> {
    let plan = inspect_plate(plate_name, plates_root)?;
    let summary = plan.summary();
    let plate_dir = if plan.is_root {
        plates_root.to_path_buf()
    } else {
        plates_root.join(plate_name)
    };
    let tar_bytes = pack_plate_tar(&plate_dir)?;
    let comp_bytes = if include_component {
        let built = build_executable_plate(plate_name, plates_root, search_roots, None)?;
        let comp = emit_component(&built.wasm_bytes, &built.module)
            .map_err(|e| format!("failed to emit WebAssembly Component for push: {e}"))?;
        Some(comp)
    } else {
        None
    };

    let tar_digest = sha256_digest(&tar_bytes);
    let comp_digest = comp_bytes.as_deref().map(sha256_digest);
    let (cfg_digest, cfg_bytes, manifest_digest, manifest_bytes) = encode_push_payloads_wasm(
        &summary,
        &tar_digest,
        tar_bytes.len(),
        comp_digest.as_deref(),
        comp_bytes.as_ref().map_or(0, Vec::len),
    )?;

    upload_blob(oci_ref, &cfg_digest, &cfg_bytes, auth_token)?;
    upload_blob(oci_ref, &tar_digest, &tar_bytes, auth_token)?;
    if let (Some(cd), Some(cb)) = (comp_digest.as_deref(), comp_bytes.as_deref()) {
        upload_blob(oci_ref, cd, cb, auth_token)?;
    }

    let resp = oci_request(
        "PUT",
        &oci_ref.manifest_url(),
        &[("Content-Type", MEDIA_TYPE_OCI_MANIFEST)],
        Some(&manifest_bytes),
        auth_token,
    )?;
    if resp.status != 200 && resp.status != 201 {
        return Err(format!(
            "OCI manifest push failed with HTTP {}: {}",
            resp.status,
            String::from_utf8_lossy(&resp.body)
        ));
    }

    Ok(OciPushResult {
        plate: summary.name,
        reference: oci_ref.display_ref(),
        merkle_blake3: summary.merkle_hash,
        manifest_digest,
        plate_tar_bytes: tar_bytes.len(),
        component_bytes: comp_bytes.map(|b| b.len()),
    })
}

fn encode_push_payloads_wasm(
    summary: &crate::spec::PlateSummary,
    tar_digest: &str,
    tar_size: usize,
    comp_digest: Option<&str>,
    comp_size: usize,
) -> Result<(String, Vec<u8>, String, Vec<u8>), String> {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u32_str(&summary.name);
    w.push_u32_str(&summary.merkle_hash);
    w.push_u8(u8::from(summary.entrypoint.is_some()));
    w.push_u32_str(summary.entrypoint.as_deref().unwrap_or(""));
    w.push_u8(u8::from(summary.allowed_effects.is_some()));
    let effs = summary.allowed_effects.as_deref().unwrap_or(&[]);
    w.push_u32(effs.len());
    for eff in effs {
        w.push_u32_str(eff);
    }
    w.push_u32_str(tar_digest);
    w.push_i64(i64::try_from(tar_size).unwrap_or(i64::MAX));
    w.push_u8(u8::from(comp_digest.is_some()));
    w.push_u32_str(comp_digest.unwrap_or(""));
    w.push_i64(i64::try_from(comp_size).unwrap_or(i64::MAX));

    let raw = call_cli_bytes(
        "oci_encode_push_payloads",
        &[WasmArg::Bytes(&w.into_vec())],
        OCI_CODEC_FUEL,
    )
    .map_err(|e| format!("cli.wasm::oci_encode_push_payloads failed: {e}"))?;
    let Some((&status, payload)) = raw.split_first() else {
        return Err("cli.wasm::oci_encode_push_payloads returned empty response".to_owned());
    };
    if status != 0 {
        return Err(String::from_utf8_lossy(payload).into_owned());
    }
    let mut r = TlvReader::new(payload, "oci_encode_push_payloads");
    let map_e = |e: crate::wasm::RuntimeError| e.to_string();
    Ok((
        r.read_str().map_err(map_e)?,
        r.read_bytes().map_err(map_e)?,
        r.read_str().map_err(map_e)?,
        r.read_bytes().map_err(map_e)?,
    ))
}

/// Pulls a Terrane Plate from an OCI registry, verifies SHA-256 digests on every blob,
/// recomputes and enforces the canonical `terrane-plate-v1` BLAKE3 Merkle hash against both
/// the manifest annotation and any `expected_blake3` pin, and installs it into `out_dir`
/// (or the local OCI Plate cache).
pub fn pull_plate_oci(
    oci_ref: &OciRef,
    expected_blake3: Option<&str>,
    out_dir: Option<&Path>,
    auth_token: Option<&str>,
) -> Result<OciPullResult, String> {
    let manifest = fetch_oci_manifest(oci_ref, auth_token)?;
    let tar_bytes = download_verified_blob(oci_ref, &manifest.tar_digest, auth_token)?;
    let comp_bytes =
        download_optional_component(manifest.comp_digest.as_deref(), oci_ref, auth_token)?;

    let staging = make_staging_dir()?;
    let result = stage_verify_and_install(
        &staging,
        &manifest,
        oci_ref,
        &tar_bytes,
        comp_bytes.as_deref(),
        expected_blake3,
        out_dir,
    );
    let _ = fs::remove_dir_all(&staging);
    result
}

fn fetch_oci_manifest(
    oci_ref: &OciRef,
    auth_token: Option<&str>,
) -> Result<ParsedManifest, String> {
    let accept =
        format!("{MEDIA_TYPE_OCI_MANIFEST}, application/vnd.docker.distribution.manifest.v2+json");
    let m_resp = oci_request(
        "GET",
        &oci_ref.manifest_url(),
        &[("Accept", &accept)],
        None,
        auth_token,
    )?;
    if m_resp.status != 200 {
        return Err(format!(
            "OCI manifest pull from '{}' failed with HTTP {}",
            oci_ref.manifest_url(),
            m_resp.status
        ));
    }
    let raw = call_cli_bytes(
        "oci_parse_manifest",
        &[
            WasmArg::Bytes(&m_resp.body),
            WasmArg::Bytes(oci_ref.repository.as_bytes()),
            WasmArg::Bytes(oci_ref.reference.as_bytes()),
        ],
        OCI_CODEC_FUEL,
    )
    .map_err(|e| format!("cli.wasm::oci_parse_manifest failed: {e}"))?;
    let Some((&status, payload)) = raw.split_first() else {
        return Err("cli.wasm::oci_parse_manifest returned empty response".to_owned());
    };
    if status != 0 {
        return Err(String::from_utf8_lossy(payload).into_owned());
    }
    let mut r = TlvReader::new(payload, "oci_parse_manifest");
    let map_e = |e: crate::wasm::RuntimeError| e.to_string();
    let manifest_digest = r.read_str().map_err(map_e)?;
    let plate_name = r.read_str().map_err(map_e)?;
    let tar_digest = r.read_str().map_err(map_e)?;
    let has_comp = r.read_u8().map_err(map_e)? != 0;
    let comp_str = r.read_str().map_err(map_e)?;
    let has_ann = r.read_u8().map_err(map_e)? != 0;
    let ann_str = r.read_str().map_err(map_e)?;
    Ok(ParsedManifest {
        manifest_digest,
        plate_name,
        tar_digest,
        comp_digest: has_comp.then_some(comp_str),
        annotated_blake3: has_ann.then_some(ann_str),
    })
}

fn download_optional_component(
    comp_digest: Option<&str>,
    oci_ref: &OciRef,
    auth_token: Option<&str>,
) -> Result<Option<Vec<u8>>, String> {
    let Some(digest) = comp_digest else {
        return Ok(None);
    };
    let raw = download_verified_blob(oci_ref, digest, auth_token)?;
    if !is_wasm_component(&raw) {
        return Err("OCI component layer is not a valid WebAssembly Component".to_owned());
    }
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(&raw)
        .map_err(|e| format!("OCI component layer failed wasmparser validation: {e}"))?;
    Ok(Some(raw))
}

#[allow(clippy::too_many_arguments)]
fn stage_verify_and_install(
    staging: &Path,
    manifest: &ParsedManifest,
    oci_ref: &OciRef,
    tar_bytes: &[u8],
    comp_bytes: Option<&[u8]>,
    expected_blake3: Option<&str>,
    out_dir: Option<&Path>,
) -> Result<OciPullResult, String> {
    let plate_name = manifest.plate_name.as_str();
    let staged_plate_dir = staging.join(plate_name);
    let unpacked = unpack_plate_tar(tar_bytes, &staged_plate_dir)?;
    let verified_plan = inspect_plate(plate_name, staging)?;
    let actual_blake3 = verified_plan.merkle_hash;

    if let Some(norm_ann) = manifest.annotated_blake3.as_deref()
        && norm_ann != actual_blake3
    {
        return Err(format!(
            "OCI plate BLAKE3 integrity failure: manifest declared blake3:{norm_ann}, unpacked plate computed blake3:{actual_blake3}"
        ));
    }
    if let Some(pin) = expected_blake3 {
        let norm_pin = pin
            .trim()
            .strip_prefix("blake3:")
            .or_else(|| pin.trim().strip_prefix("BLAKE3:"))
            .unwrap_or(pin.trim());
        if norm_pin != actual_blake3 {
            return Err(format!(
                "OCI plate BLAKE3 pin mismatch: expected blake3:{norm_pin}, got blake3:{actual_blake3}"
            ));
        }
    }

    let install_dir = out_dir.map_or_else(
        || default_oci_plates_root().join(plate_name),
        Path::to_path_buf,
    );
    install_staged_dir(&staged_plate_dir, &install_dir)?;

    let component_path = if let Some(cb) = comp_bytes {
        let leaf = plate_name.rsplit('/').next().unwrap_or(plate_name);
        let cpath = install_dir
            .join(".trn")
            .join("build")
            .join(format!("{leaf}.component.wasm"));
        if let Some(parent) = cpath.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed creating '{}': {e}", parent.display()))?;
        }
        fs::write(&cpath, cb).map_err(|e| format!("failed writing '{}': {e}", cpath.display()))?;
        Some(cpath.display().to_string())
    } else {
        None
    };

    Ok(OciPullResult {
        plate: plate_name.to_owned(),
        reference: oci_ref.display_ref(),
        merkle_blake3: actual_blake3,
        manifest_digest: manifest.manifest_digest.clone(),
        installed_dir: install_dir.display().to_string(),
        files_unpacked: unpacked.len(),
        component_path,
    })
}

fn upload_blob(
    oci_ref: &OciRef,
    digest: &str,
    data: &[u8],
    auth_token: Option<&str>,
) -> Result<(), String> {
    let head = oci_request("HEAD", &oci_ref.blob_url(digest), &[], None, auth_token)?;
    if head.status == 200 {
        return Ok(());
    }
    let start = oci_request(
        "POST",
        &oci_ref.upload_start_url(),
        &[],
        Some(&[]),
        auth_token,
    )?;
    if start.status != 202 && start.status != 201 {
        return Err(format!(
            "OCI blob upload initiation failed with HTTP {}",
            start.status
        ));
    }
    let loc = start
        .headers
        .get("location")
        .ok_or_else(|| "OCI upload initiation missing 'Location' header".to_owned())?;
    let base_upload = if loc.starts_with("http://") || loc.starts_with("https://") {
        loc.clone()
    } else if loc.starts_with('/') {
        format!("{}{loc}", oci_ref.base_url())
    } else {
        format!("{}/{loc}", oci_ref.base_url())
    };
    let sep = if base_upload.contains('?') { '&' } else { '?' };
    let put_url = format!("{base_upload}{sep}digest={digest}");
    let put = oci_request(
        "PUT",
        &put_url,
        &[("Content-Type", "application/octet-stream")],
        Some(data),
        auth_token,
    )?;
    if put.status != 201 && put.status != 200 {
        return Err(format!(
            "OCI blob upload for '{digest}' failed with HTTP {}",
            put.status
        ));
    }
    Ok(())
}

fn download_verified_blob(
    oci_ref: &OciRef,
    expected_digest: &str,
    auth_token: Option<&str>,
) -> Result<Vec<u8>, String> {
    let resp = oci_request(
        "GET",
        &oci_ref.blob_url(expected_digest),
        &[],
        None,
        auth_token,
    )?;
    if resp.status != 200 {
        return Err(format!(
            "OCI blob download '{expected_digest}' failed with HTTP {}",
            resp.status
        ));
    }
    let actual = sha256_digest(&resp.body);
    if actual != expected_digest {
        return Err(format!(
            "OCI blob SHA-256 mismatch: expected {expected_digest}, got {actual}"
        ));
    }
    Ok(resp.body)
}

fn make_staging_dir() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!(
        "terrane_oci_stage_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create staging dir '{}': {e}", dir.display()))?;
    Ok(dir)
}

fn install_staged_dir(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.exists() {
        fs::remove_dir_all(dst)
            .map_err(|e| format!("failed to clean target dir '{}': {e}", dst.display()))?;
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create parent '{}': {e}", parent.display()))?;
    }
    copy_dir_recursive(src, dst)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("failed to create '{}': {e}", dst.display()))?;
    for entry in
        fs::read_dir(src).map_err(|e| format!("failed to read '{}': {e}", src.display()))?
    {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| {
                format!(
                    "failed to copy '{}' -> '{}': {e}",
                    from.display(),
                    to.display()
                )
            })?;
        }
    }
    Ok(())
}
