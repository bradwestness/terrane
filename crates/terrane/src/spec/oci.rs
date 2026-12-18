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
use std::collections::BTreeMap;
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

/// Parsed OCI registry reference (`[oci://|http://|https://]<registry>/<repo>[:<tag>|@<digest>]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OciRef {
    /// Transport scheme (`"https"` or `"http"`).
    pub scheme: String,
    /// Registry authority (`"ghcr.io"`, `"127.0.0.1:5000"`, etc.).
    pub registry: String,
    /// Repository path (e.g. `"bradwestness/terrane-greeter"`).
    pub repository: String,
    /// Tag (`"0.1.0"`, `"latest"`) or digest (`"sha256:..."`).
    pub reference: String,
}

impl OciRef {
    /// Parses and validates an OCI Plate reference string via self-hosted `cli/oci/ref_codec`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let out = call_cli_bytes(
            "oci_parse_ref",
            &[WasmArg::Bytes(raw.as_bytes())],
            5_000_000,
        )
        .map_err(|e| format!("self-hosted oci_parse_ref failed: {e}"))?;
        let payload = decode_status(&out, "oci_parse_ref")?;
        let mut r = TlvReader::new(&payload, "oci_parse_ref");
        let e = |err: crate::wasm::RuntimeError| err.to_string();
        Ok(Self {
            scheme: r.read_str().map_err(e)?,
            registry: r.read_str().map_err(e)?,
            repository: r.read_str().map_err(e)?,
            reference: r.read_str().map_err(e)?,
        })
    }

    pub(crate) fn display_ref(&self) -> String {
        let sep = if self.reference.starts_with("sha256:") {
            "@"
        } else {
            ":"
        };
        format!(
            "{}/{}{sep}{}",
            self.registry, self.repository, self.reference
        )
    }
}

/// Returns the local OCI Plate cache directory (`TERRANE_OCI_CACHE`, `$XDG_CACHE_HOME/terrane/oci`,
/// or `$HOME/.cache/terrane/oci`).
#[must_use]
pub fn default_oci_cache_dir() -> PathBuf {
    let env_ne = |k| std::env::var(k).ok().filter(|s| !s.trim().is_empty());
    env_ne("TERRANE_OCI_CACHE")
        .map(PathBuf::from)
        .or_else(|| env_ne("XDG_CACHE_HOME").map(|p| PathBuf::from(p).join("terrane/oci")))
        .or_else(|| env_ne("HOME").map(|p| PathBuf::from(p).join(".cache/terrane/oci")))
        .unwrap_or_else(|| PathBuf::from(".terrane/oci-cache"))
}

/// Returns `<default_oci_cache_dir()>/plates`, searched automatically for pulled Plates.
#[must_use]
pub fn default_oci_plates_root() -> PathBuf {
    default_oci_cache_dir().join("plates")
}

/// Resolves an optional OCI auth token from `explicit` or `TERRANE_OCI_TOKEN` / `GITHUB_TOKEN`.
#[must_use]
pub fn resolve_oci_token(explicit: Option<&str>) -> Option<String> {
    explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            std::env::var("TERRANE_OCI_TOKEN")
                .ok()
                .or_else(|| std::env::var("GITHUB_TOKEN").ok())
                .filter(|s| !s.trim().is_empty())
        })
}

/// Summary returned after pushing a Plate to an OCI registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OciPushResult {
    /// Plate namespace pushed.
    pub plate: String,
    /// Target OCI reference string.
    pub reference: String,
    /// Canonical `terrane-plate-v1` BLAKE3 Merkle hash of the Plate.
    pub merkle_blake3: String,
    /// OCI manifest `sha256:...` digest.
    pub manifest_digest: String,
    /// Source tarball layer bytes.
    pub plate_tar_bytes: usize,
    /// Attached WebAssembly Component layer bytes (if `--component`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_bytes: Option<usize>,
}

/// Summary returned after pulling and verifying a Plate from an OCI registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OciPullResult {
    /// Plate namespace pulled.
    pub plate: String,
    /// Source OCI reference string.
    pub reference: String,
    /// Verified canonical `terrane-plate-v1` BLAKE3 Merkle hash.
    pub merkle_blake3: String,
    /// OCI manifest `sha256:...` digest.
    pub manifest_digest: String,
    /// Installed Plate directory on disk.
    pub installed_dir: String,
    /// Number of Plate files unpacked.
    pub files_unpacked: usize,
    /// Path to verified `.component.wasm` artifact if present in the OCI manifest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_path: Option<String>,
}

fn decode_status(out: &[u8], label: &str) -> Result<Vec<u8>, String> {
    match out.first().copied() {
        Some(0) => Ok(out[1..].to_vec()),
        Some(_) => Err(String::from_utf8_lossy(&out[1..]).into_owned()),
        None => Err(format!("cli.wasm::{label} returned empty response")),
    }
}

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
    let manifest_digest = TlvReader::new(&payload, "oci_push_remote")
        .read_str()
        .map_err(|e| e.to_string())?;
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
            "OCI plate BLAKE3 integrity failure: manifest declared blake3:{ann}, unpacked computed blake3:{actual}"
        ));
    }
    if let Some(pin) = expected_blake3 {
        let norm = pin
            .trim()
            .strip_prefix("blake3:")
            .or_else(|| pin.trim().strip_prefix("BLAKE3:"))
            .unwrap_or(pin.trim());
        if norm != actual {
            return Err(format!(
                "OCI plate BLAKE3 pin mismatch: expected blake3:{norm}, got blake3:{actual}"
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
            .join(".trn/build")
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

/// Packs canonical Terrane Plate files inside `plate_dir` into a deterministic POSIX USTAR `.tar`.
pub fn pack_plate_tar(plate_dir: &Path) -> Result<Vec<u8>, String> {
    if !plate_dir.is_dir() {
        return Err(format!(
            "plate directory '{}' does not exist",
            plate_dir.display()
        ));
    }
    let cfg = RunConfig {
        fuel_limit: OCI_REMOTE_FUEL,
        fs_host_root: Some(plate_dir.to_path_buf()),
        fs_read_only: true,
        fs_max_file_bytes: 32 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "oci_pack_plate_tar",
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_pack_plate_tar failed: {e}"))?;
    decode_status(&run.output_bytes.unwrap_or_default(), "oci_pack_plate_tar")
}

/// Encodes `files` (sorted POSIX relative paths -> bytes) as a deterministic POSIX USTAR archive.
pub fn encode_ustar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32(files.len());
    for (rel, data) in files {
        w.push_u32_str(rel);
        w.push_u32_bytes(data);
    }
    let out = call_cli_bytes(
        "oci_encode_ustar",
        &[WasmArg::Bytes(&w.into_vec())],
        OCI_REMOTE_FUEL,
    )
    .map_err(|e| format!("self-hosted oci_encode_ustar failed: {e}"))?;
    decode_status(&out, "oci_encode_ustar")
}

/// Validates and extracts a POSIX USTAR `.tar` archive into `dst_dir`.
pub fn unpack_plate_tar(tar_bytes: &[u8], dst_dir: &Path) -> Result<Vec<String>, String> {
    fs::create_dir_all(dst_dir)
        .map_err(|e| format!("failed to create '{}': {e}", dst_dir.display()))?;
    let cfg = RunConfig {
        fuel_limit: OCI_REMOTE_FUEL,
        fs_host_root: Some(dst_dir.to_path_buf()),
        fs_read_only: false,
        fs_max_file_bytes: 32 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "oci_unpack_plate_tar",
        &[WasmArg::Bytes(tar_bytes)],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted oci_unpack_plate_tar failed: {e}"))?;
    let payload = decode_status(
        &run.output_bytes.unwrap_or_default(),
        "oci_unpack_plate_tar",
    )?;
    let mut paths = TlvReader::new(&payload, "oci_unpack_plate_tar")
        .read_str_list()
        .map_err(|e| e.to_string())?;
    paths.sort();
    Ok(paths)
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
            fs::copy(&from, &to)
                .map_err(|e| format!("failed to copy '{}': {e}", from.display()))?;
        }
    }
    Ok(())
}
