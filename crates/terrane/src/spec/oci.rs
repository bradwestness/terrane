//! OCI Distribution Spec v1.1 push & pull workflows for BLAKE3-pinned Terrane Plates
//! (`ghcr.io` / `wkg`-compatible OCI artifacts carrying `application/vnd.terrane.plate.v1+tar`
//! and optional `application/vnd.wasm.component.v1+wasm` layers).

use crate::spec::executable::build_executable_plate;
use crate::spec::markdown::is_valid_namespace;
use crate::spec::oci_http::oci_request;
pub use crate::spec::oci_ref::{
    MEDIA_TYPE_OCI_MANIFEST, MEDIA_TYPE_PLATE_CONFIG, MEDIA_TYPE_PLATE_TAR,
    MEDIA_TYPE_WASM_COMPONENT, OciPullResult, OciPushResult, OciRef, default_oci_cache_dir,
    default_oci_plates_root, resolve_oci_token,
};
use crate::spec::oci_ref::{OciDescriptor, OciManifest, PlateOciConfig};
use crate::spec::oci_sha256::sha256_digest;
use crate::spec::oci_tar::{pack_plate_tar, unpack_plate_tar};
use crate::spec::plate_plan::inspect_plate;
use crate::wasm::{emit_component, is_wasm_component};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use wasmparser::{Validator, WasmFeatures};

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

    let cfg_bytes = serde_json::to_vec_pretty(&PlateOciConfig {
        plate: summary.name.clone(),
        merkle_blake3: summary.merkle_hash.clone(),
        entrypoint: summary.entrypoint.clone(),
        allowed_effects: summary.allowed_effects.clone(),
        has_component: comp_bytes.is_some(),
    })
    .map_err(|e| format!("failed to serialize OCI config: {e}"))?;
    let cfg_digest = sha256_digest(&cfg_bytes);
    let tar_digest = sha256_digest(&tar_bytes);

    upload_blob(oci_ref, &cfg_digest, &cfg_bytes, auth_token)?;
    upload_blob(oci_ref, &tar_digest, &tar_bytes, auth_token)?;

    let layers = upload_and_describe_layers(
        oci_ref,
        &summary.name,
        &tar_digest,
        tar_bytes.len(),
        comp_bytes.as_deref(),
        auth_token,
    )?;

    let manifest_bytes = encode_plate_manifest(
        &summary.name,
        &summary.merkle_hash,
        cfg_digest,
        cfg_bytes.len(),
        layers,
    )?;
    let manifest_digest = sha256_digest(&manifest_bytes);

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

fn upload_and_describe_layers(
    oci_ref: &OciRef,
    plate_name: &str,
    tar_digest: &str,
    tar_len: usize,
    comp_bytes: Option<&[u8]>,
    auth_token: Option<&str>,
) -> Result<Vec<OciDescriptor>, String> {
    let mut layers = vec![OciDescriptor {
        media_type: MEDIA_TYPE_PLATE_TAR.to_owned(),
        digest: tar_digest.to_owned(),
        size: tar_len,
        annotations: BTreeMap::from([(
            "org.opencontainers.image.title".to_owned(),
            format!("{}.tar", plate_name.replace('/', "_")),
        )]),
    }];
    if let Some(cb) = comp_bytes {
        let c_digest = sha256_digest(cb);
        upload_blob(oci_ref, &c_digest, cb, auth_token)?;
        layers.push(OciDescriptor {
            media_type: MEDIA_TYPE_WASM_COMPONENT.to_owned(),
            digest: c_digest,
            size: cb.len(),
            annotations: BTreeMap::from([(
                "org.opencontainers.image.title".to_owned(),
                format!("{}.component.wasm", plate_name.replace('/', "_")),
            )]),
        });
    }
    Ok(layers)
}

fn encode_plate_manifest(
    plate_name: &str,
    merkle_hash: &str,
    cfg_digest: String,
    cfg_len: usize,
    layers: Vec<OciDescriptor>,
) -> Result<Vec<u8>, String> {
    let mut annotations = BTreeMap::new();
    annotations.insert("org.terrane.plate.name".to_owned(), plate_name.to_owned());
    annotations.insert(
        "org.terrane.plate.blake3".to_owned(),
        merkle_hash.to_owned(),
    );
    annotations.insert(
        "org.opencontainers.image.title".to_owned(),
        plate_name.to_owned(),
    );
    let manifest = OciManifest {
        schema_version: 2,
        media_type: MEDIA_TYPE_OCI_MANIFEST.to_owned(),
        config: OciDescriptor {
            media_type: MEDIA_TYPE_PLATE_CONFIG.to_owned(),
            digest: cfg_digest,
            size: cfg_len,
            annotations: BTreeMap::new(),
        },
        layers,
        annotations,
    };
    serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("failed to serialize OCI manifest: {e}"))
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
    let (manifest, manifest_digest) = fetch_oci_manifest(oci_ref, auth_token)?;
    let plate_layer = manifest
        .layers
        .iter()
        .find(|l| l.media_type == MEDIA_TYPE_PLATE_TAR)
        .ok_or_else(|| {
            format!("OCI manifest missing required '{MEDIA_TYPE_PLATE_TAR}' plate layer")
        })?;
    let tar_bytes = download_verified_blob(oci_ref, &plate_layer.digest, auth_token)?;
    let comp_bytes = download_optional_component(&manifest, oci_ref, auth_token)?;

    let plate_name = resolve_manifest_plate_name(&manifest, oci_ref)?;
    let staging = make_staging_dir()?;
    let result = stage_verify_and_install(
        &staging,
        &plate_name,
        &manifest,
        &manifest_digest,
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
) -> Result<(OciManifest, String), String> {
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
    let manifest_digest = sha256_digest(&m_resp.body);
    if oci_ref.reference.starts_with("sha256:") && manifest_digest != oci_ref.reference {
        return Err(format!(
            "OCI manifest digest mismatch: expected {}, got {manifest_digest}",
            oci_ref.reference
        ));
    }
    let manifest: OciManifest = serde_json::from_slice(&m_resp.body)
        .map_err(|e| format!("invalid OCI manifest JSON: {e}"))?;
    Ok((manifest, manifest_digest))
}

fn download_optional_component(
    manifest: &OciManifest,
    oci_ref: &OciRef,
    auth_token: Option<&str>,
) -> Result<Option<Vec<u8>>, String> {
    let Some(cl) = manifest
        .layers
        .iter()
        .find(|l| l.media_type == MEDIA_TYPE_WASM_COMPONENT)
    else {
        return Ok(None);
    };
    let raw = download_verified_blob(oci_ref, &cl.digest, auth_token)?;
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
    plate_name: &str,
    manifest: &OciManifest,
    manifest_digest: &str,
    oci_ref: &OciRef,
    tar_bytes: &[u8],
    comp_bytes: Option<&[u8]>,
    expected_blake3: Option<&str>,
    out_dir: Option<&Path>,
) -> Result<OciPullResult, String> {
    let staged_plate_dir = staging.join(plate_name);
    let unpacked = unpack_plate_tar(tar_bytes, &staged_plate_dir)?;
    let verified_plan = inspect_plate(plate_name, staging)?;
    let actual_blake3 = verified_plan.merkle_hash;

    if let Some(annotated) = manifest.annotations.get("org.terrane.plate.blake3") {
        let norm_ann = strip_blake3_prefix(annotated);
        if norm_ann != actual_blake3 {
            return Err(format!(
                "OCI plate BLAKE3 integrity failure: manifest declared blake3:{norm_ann}, unpacked plate computed blake3:{actual_blake3}"
            ));
        }
    }
    if let Some(pin) = expected_blake3 {
        let norm_pin = strip_blake3_prefix(pin);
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
        manifest_digest: manifest_digest.to_owned(),
        installed_dir: install_dir.display().to_string(),
        files_unpacked: unpacked.len(),
        component_path,
    })
}

fn resolve_manifest_plate_name(manifest: &OciManifest, oci_ref: &OciRef) -> Result<String, String> {
    let name = manifest
        .annotations
        .get("org.terrane.plate.name")
        .cloned()
        .unwrap_or_else(|| {
            oci_ref
                .repository
                .rsplit('/')
                .next()
                .unwrap_or("plate")
                .to_owned()
        });
    if !is_valid_namespace(&name) {
        return Err(format!(
            "unsafe or invalid plate namespace '{name}' in OCI manifest"
        ));
    }
    Ok(name)
}

fn strip_blake3_prefix(raw: &str) -> &str {
    raw.trim()
        .strip_prefix("blake3:")
        .or_else(|| raw.trim().strip_prefix("BLAKE3:"))
        .unwrap_or(raw.trim())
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
