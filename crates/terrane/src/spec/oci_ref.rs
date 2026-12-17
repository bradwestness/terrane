//! OCI reference parser (`OciRef`), media-type constants, local OCI cache path helpers,
//! and OCI Distribution Spec v1.1 manifest / config JSON schemas.

use crate::wasm::tlv::TlvReader;
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Standard OCI Image Manifest v1.1 media type.
pub const MEDIA_TYPE_OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
/// Terrane Plate OCI config descriptor media type.
pub const MEDIA_TYPE_PLATE_CONFIG: &str = "application/vnd.terrane.plate.config.v1+json";
/// Terrane Plate deterministic USTAR source/spec tarball layer media type.
pub const MEDIA_TYPE_PLATE_TAR: &str = "application/vnd.terrane.plate.v1+tar";
/// Standard Bytecode Alliance / `wkg` WebAssembly Component OCI layer media type.
pub const MEDIA_TYPE_WASM_COMPONENT: &str = "application/vnd.wasm.component.v1+wasm";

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
        let cfg = RunConfig {
            fuel_limit: 5_000_000,
            ..RunConfig::default()
        };
        let run = run_wasm_with_bytes(
            BOOTSTRAP_CLI_WASM,
            "oci_parse_ref",
            raw.as_bytes(),
            &[],
            OutputKind::Bytes,
            &cfg,
        )
        .map_err(|e| format!("self-hosted oci_parse_ref failed: {e}"))?;
        let out = run.output_bytes.unwrap_or_default();
        match out.first().copied() {
            Some(0) => {
                let mut r = TlvReader::new(&out[1..], "oci_parse_ref");
                Ok(Self {
                    scheme: r.read_str().map_err(|e| e.to_string())?,
                    registry: r.read_str().map_err(|e| e.to_string())?,
                    repository: r.read_str().map_err(|e| e.to_string())?,
                    reference: r.read_str().map_err(|e| e.to_string())?,
                })
            }
            Some(_) => Err(String::from_utf8_lossy(&out[1..]).into_owned()),
            None => Err("cli.wasm::oci_parse_ref returned empty response".to_owned()),
        }
    }

    pub(crate) fn base_url(&self) -> String {
        format!("{}://{}", self.scheme, self.registry)
    }

    pub(crate) fn manifest_url(&self) -> String {
        format!(
            "{}/v2/{}/manifests/{}",
            self.base_url(),
            self.repository,
            self.reference
        )
    }

    pub(crate) fn blob_url(&self, digest: &str) -> String {
        format!("{}/v2/{}/blobs/{digest}", self.base_url(), self.repository)
    }

    pub(crate) fn upload_start_url(&self) -> String {
        format!("{}/v2/{}/blobs/uploads/", self.base_url(), self.repository)
    }

    pub(crate) fn display_ref(&self) -> String {
        if self.reference.starts_with("sha256:") {
            format!("{}/{}@{}", self.registry, self.repository, self.reference)
        } else {
            format!("{}/{}:{}", self.registry, self.repository, self.reference)
        }
    }
}

/// Returns the local OCI Plate cache directory (`TERRANE_OCI_CACHE`, `$XDG_CACHE_HOME/terrane/oci`,
/// or `$HOME/.cache/terrane/oci`).
#[must_use]
pub fn default_oci_cache_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("TERRANE_OCI_CACHE")
        && !explicit.trim().is_empty()
    {
        return PathBuf::from(explicit);
    }
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("terrane").join("oci");
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home)
            .join(".cache")
            .join("terrane")
            .join("oci");
    }
    PathBuf::from(".terrane").join("oci-cache")
}

/// Returns `<default_oci_cache_dir()>/plates`, searched automatically for pulled Plates.
#[must_use]
pub fn default_oci_plates_root() -> PathBuf {
    default_oci_cache_dir().join("plates")
}

/// Resolves an optional OCI authentication token from `explicit` or environment variables
/// (`TERRANE_OCI_TOKEN` / `GITHUB_TOKEN`).
#[must_use]
pub fn resolve_oci_token(explicit: Option<&str>) -> Option<String> {
    if let Some(tok) = explicit
        && !tok.trim().is_empty()
    {
        return Some(tok.trim().to_owned());
    }
    std::env::var("TERRANE_OCI_TOKEN")
        .ok()
        .or_else(|| std::env::var("GITHUB_TOKEN").ok())
        .filter(|s| !s.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct OciDescriptor {
    #[serde(rename = "mediaType")]
    pub(crate) media_type: String,
    pub(crate) digest: String,
    pub(crate) size: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) annotations: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct OciManifest {
    #[serde(rename = "schemaVersion")]
    pub(crate) schema_version: u32,
    #[serde(rename = "mediaType")]
    pub(crate) media_type: String,
    pub(crate) config: OciDescriptor,
    pub(crate) layers: Vec<OciDescriptor>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) annotations: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PlateOciConfig {
    pub(crate) plate: String,
    pub(crate) merkle_blake3: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) entrypoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) allowed_effects: Option<Vec<String>>,
    pub(crate) has_component: bool,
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
