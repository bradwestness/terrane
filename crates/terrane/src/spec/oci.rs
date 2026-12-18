//! OCI Distribution Spec v1.1 reference parser, USTAR archive bridge, and push/pull host shim
//! over self-hosted `cli.wasm`.

use crate::spec::executable::build_executable_plate;
use crate::spec::plate_plan::inspect_plate;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, emit_component,
    is_wasm_component, run_wasm_args,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use wasmparser::{Validator, WasmFeatures};

/// Standard OCI Image Manifest v1.1 media type.
pub const MEDIA_TYPE_OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
/// Terrane Plate OCI config descriptor media type.
pub const MEDIA_TYPE_PLATE_CONFIG: &str = "application/vnd.terrane.plate.config.v1+json";
/// Terrane Plate deterministic USTAR source/spec tarball layer media type.
pub const MEDIA_TYPE_PLATE_TAR: &str = "application/vnd.terrane.plate.v1+tar";
/// Standard Bytecode Alliance / `wkg` WebAssembly Component OCI layer media type.
pub const MEDIA_TYPE_WASM_COMPONENT: &str = "application/vnd.wasm.component.v1+wasm";

const OCI_REMOTE_FUEL: u64 = 2_000_000_000;
const OCI_MAX_HTTP_BYTES: usize = 64 * 1024 * 1024;

fn call_oci_remote(fn_name: &str, req: &[u8]) -> Result<Vec<u8>, String> {
    let cfg = RunConfig {
        fuel_limit: OCI_REMOTE_FUEL,
        http_live: true,
        http_max_response_bytes: OCI_MAX_HTTP_BYTES,
        ..RunConfig::default()
    };
    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        fn_name,
        &[WasmArg::Bytes(req)],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted cli.wasm::{fn_name} failed: {e}"))?
    .output_bytes
    .ok_or_else(|| format!("cli.wasm::{fn_name} returned no bytes"))?;
    decode_status(&raw, fn_name)
}

fn push_ref_hdr(w: &mut TlvWriter, oci_ref: &OciRef, auth_token: Option<&str>) {
    w.push_u32_str(&oci_ref.scheme);
    w.push_u32_str(&oci_ref.registry);
    w.push_u32_str(&oci_ref.repository);
    w.push_u32_str(&oci_ref.reference);
    w.push_u32_str(auth_token.unwrap_or(""));
}

/// Packs, verifies, and pushes a standalone Terrane Plate to an OCI Distribution Spec v1.1 registry.
pub fn push_plate_oci(
    plate_name: &str,
    plates_root: &Path,
    search_roots: &[PathBuf],
    oci_ref: &OciRef,
    include_component: bool,
    auth_token: Option<&str>,
) -> Result<OciPushResult, String> {
    let plan = inspect_plate(plate_name, plates_root)?;
    let plate_dir = if plan.is_root {
        plates_root.to_path_buf()
    } else {
        plates_root.join(plate_name)
    };
    let tar_bytes = pack_plate_tar(&plate_dir)?;
    let component_bytes = include_component
        .then(|| {
            let built = build_executable_plate(plate_name, plates_root, search_roots, None)?;
            emit_component(&built.wasm_bytes, &built.module)
                .map_err(|e| format!("failed emitting component layer for '{plate_name}': {e}"))
        })
        .transpose()?;
    let summary = plan.summary();
    let mut w = TlvWriter::with_capacity(
        512 + tar_bytes.len() + component_bytes.as_ref().map_or(0, Vec::len),
    );
    push_ref_hdr(&mut w, oci_ref, auth_token);
    w.push_u32_str(&plan.name);
    w.push_u32_str(&plan.merkle_hash);
    w.push_u8(u8::from(summary.entrypoint.is_some()));
    w.push_u32_str(summary.entrypoint.as_deref().unwrap_or(""));
    w.push_u8(u8::from(summary.allowed_effects.is_some()));
    let effs = summary.allowed_effects.as_deref().unwrap_or(&[]);
    w.push_u32(effs.len());
    for eff in effs {
        w.push_u32_str(eff);
    }
    w.push_u32_bytes(&tar_bytes);
    w.push_u8(u8::from(component_bytes.is_some()));
    w.push_u32_bytes(component_bytes.as_deref().unwrap_or(&[]));
    let payload = call_oci_remote("oci_push_remote", &w.into_vec())?;
    let mut r = TlvReader::new(&payload, "oci_push_remote");
    let manifest_digest = r.read_str().map_err(|e| e.to_string())?;

    Ok(OciPushResult {
        plate: plan.name,
        reference: oci_ref.display_ref(),
        merkle_blake3: plan.merkle_hash,
        manifest_digest,
        plate_tar_bytes: tar_bytes.len(),
        component_bytes: component_bytes.map(|b| b.len()),
    })
}

/// Pulls a Terrane Plate from an OCI registry, verifies BLAKE3 Merkle integrity, and installs it.
pub fn pull_plate_oci(
    oci_ref: &OciRef,
    expected_blake3: Option<&str>,
    out_dir: Option<&Path>,
    auth_token: Option<&str>,
) -> Result<OciPullResult, String> {
    let mut w = TlvWriter::with_capacity(256);
    push_ref_hdr(&mut w, oci_ref, auth_token);
    let payload = call_oci_remote("oci_pull_remote", &w.into_vec())?;
    let mut r = TlvReader::new(&payload, "oci_pull_remote");
    let e = |err: crate::wasm::RuntimeError| err.to_string();
    let (manifest_digest, plate_name, has_ann, ann_str, tar_bytes, has_comp, comp_raw) = (
        r.read_str().map_err(e)?,
        r.read_str().map_err(e)?,
        r.read_u8().map_err(e)? != 0,
        r.read_str().map_err(e)?,
        r.read_bytes().map_err(e)?,
        r.read_u8().map_err(e)? != 0,
        r.read_bytes().map_err(e)?,
    );
    let comp_bytes = if has_comp {
        if !is_wasm_component(&comp_raw) {
            return Err("OCI component layer is not a valid WebAssembly Component".to_owned());
        }
        Validator::new_with_features(WasmFeatures::all())
            .validate_all(&comp_raw)
            .map_err(|err| format!("OCI component layer failed wasmparser validation: {err}"))?;
        Some(comp_raw)
    } else {
        None
    };
    let staging = std::env::temp_dir().join(format!(
        "terrane_oci_stage_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&staging).map_err(|err| format!("failed to create staging dir: {err}"))?;
    let res = stage_verify_and_install(
        &staging,
        &plate_name,
        &manifest_digest,
        has_ann.then_some(ann_str.as_str()),
        oci_ref,
        &tar_bytes,
        comp_bytes.as_deref(),
        expected_blake3,
        out_dir,
    );
    let _ = fs::remove_dir_all(&staging);
    res
}

#[allow(clippy::too_many_arguments)]
fn stage_verify_and_install(
    staging: &Path,
    plate_name: &str,
    manifest_digest: &str,
    annotated_blake3: Option<&str>,
    oci_ref: &OciRef,
    tar_bytes: &[u8],
    comp_bytes: Option<&[u8]>,
    expected_blake3: Option<&str>,
    out_dir: Option<&Path>,
) -> Result<OciPullResult, String> {
    let staged_plate_dir = staging.join(plate_name);
    let unpacked = unpack_plate_tar(tar_bytes, &staged_plate_dir)?;
    let actual = inspect_plate(plate_name, staging)?.merkle_hash;
    if let Some(ann) = annotated_blake3
        && ann != actual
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
        if norm != actual {
            return Err(format!(
                "OCI plate BLAKE3 pin mismatch: expected blake3:{norm_pin}, got blake3:{actual_blake3}"
            ));
        }
    }
    let install_dir = out_dir.map_or_else(
        || default_oci_plates_root().join(plate_name),
        Path::to_path_buf,
    );
    if install_dir.exists() {
        fs::remove_dir_all(&install_dir).map_err(|e| format!("failed to clean target dir: {e}"))?;
    }
    if let Some(parent) = install_dir.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create parent dir: {e}"))?;
    }
    if fs::rename(&staged_plate_dir, &install_dir).is_err() {
        copy_dir_recursive(&staged_plate_dir, &install_dir)?;
    }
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
        merkle_blake3: actual,
        manifest_digest: manifest_digest.to_owned(),
        installed_dir: install_dir.display().to_string(),
        files_unpacked: unpacked.len(),
        component_path,
    })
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

/// Encodes `files` (sorted POSIX relative paths -> bytes) as a deterministic POSIX USTAR archive.
pub fn encode_ustar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32(files.len());
    for (rel, data) in files {
        w.push_u32_str(rel);
        w.push_u32_bytes(data);
    }
    copy_dir_recursive(src, dst)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("failed to create '{}': {e}", dst.display()))?;
    for entry in
        fs::read_dir(src).map_err(|e| format!("failed to read '{}': {e}", src.display()))?
    {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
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
