//! CLI handlers for OCI Plate distribution (`terrane plate pull` / `terrane plate push`).

use crate::cli::spec_cmd::default_plates_root;
use anyhow::Result;
use std::path::Path;
use terrane::spec::{
    OciRef, VerifyConfig, pull_plate_oci, push_plate_oci, resolve_oci_token, resolve_plate_target,
};

/// Pulls a BLAKE3-verified Terrane Plate from an OCI registry (`ghcr.io` / `wkg`).
pub(crate) fn cmd_pull_plate(
    oci_ref_raw: &str,
    expected_hash: Option<&str>,
    out_dir: Option<&Path>,
    json: bool,
) -> Result<()> {
    let oci_ref = OciRef::parse(oci_ref_raw).map_err(anyhow::Error::msg)?;
    let token = resolve_oci_token(None);
    let res = pull_plate_oci(&oci_ref, expected_hash, out_dir, token.as_deref())
        .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else {
        let comp = res
            .component_path
            .as_deref()
            .map_or_else(String::new, |p| format!(", component={p}"));
        println!(
            "plate pull ok: '{}' ({} file(s), blake3:{}) -> {}{comp}",
            res.plate,
            res.files_unpacked,
            &res.merkle_blake3[..16],
            res.installed_dir
        );
    }
    Ok(())
}

/// Packs, verifies, and pushes a Terrane Plate (with optional `.component.wasm`) to an OCI registry.
pub(crate) fn cmd_push_plate(
    plate_target: &str,
    oci_ref_raw: &str,
    plates_dir: Option<&Path>,
    include_component: bool,
    json: bool,
) -> Result<()> {
    let oci_ref = OciRef::parse(oci_ref_raw).map_err(anyhow::Error::msg)?;
    let default_root = plates_dir.map_or_else(default_plates_root, Path::to_path_buf);
    let (plate_name, plates_root) =
        resolve_plate_target(Some(Path::new(plate_target)), &default_root)
            .map_err(anyhow::Error::msg)?;
    let mut search_roots = vec![plates_root.clone()];
    for r in VerifyConfig::default().plate_search_roots {
        if !search_roots.contains(&r) {
            search_roots.push(r);
        }
    }
    let token = resolve_oci_token(None);
    let res = push_plate_oci(
        &plate_name,
        &plates_root,
        &search_roots,
        &oci_ref,
        include_component,
        token.as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else {
        let comp = res
            .component_bytes
            .map_or_else(String::new, |n| format!(", component={n}B"));
        println!(
            "plate push ok: '{}' -> {} (tar={}B{comp}, blake3:{}, {})",
            res.plate,
            res.reference,
            res.plate_tar_bytes,
            &res.merkle_blake3[..16],
            res.manifest_digest
        );
    }
    Ok(())
}
