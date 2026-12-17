//! Self-hosted FIPS 180-4 / RFC 6234 SHA-256 bridge backed by `std/alloc/sha256` inside
//! `plates/cli/.trn/bootstrap/cli.wasm`.

use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes};

/// Computes the 32-byte SHA-256 digest of `data` via self-hosted `std/alloc/sha256`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        ..RunConfig::default()
    };
    let bytes = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "sha256_digest",
        data,
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .ok()
    .and_then(|r| r.output_bytes)
    .unwrap_or_default();
    let mut out = [0u8; 32];
    if bytes.len() == 32 {
        out.copy_from_slice(&bytes);
    }
    out
}

/// Computes the lowercase 64-character hex SHA-256 digest of `data` via self-hosted `std/alloc/sha256`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let cfg = RunConfig {
        fuel_limit: 500_000_000,
        ..RunConfig::default()
    };
    let bytes = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "sha256_hex",
        data,
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .ok()
    .and_then(|r| r.output_bytes)
    .unwrap_or_default();
    String::from_utf8(bytes).unwrap_or_default()
}

/// Computes the OCI-formatted digest string `"sha256:<64-hex>"` of `data`.
#[must_use]
pub fn sha256_digest(data: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(data))
}
