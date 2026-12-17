//! Self-hosted FIPS 180-4 / RFC 6234 SHA-256 bridge backed by `std/alloc/sha256` inside
//! `plates/cli/.trn/bootstrap/cli.wasm`.

use crate::wasm::{WasmArg, call_cli_bytes};

const SHA256_FUEL: u64 = 500_000_000;

/// Computes the 32-byte SHA-256 digest of `data` via self-hosted `std/alloc/sha256`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let bytes =
        call_cli_bytes("sha256_digest", &[WasmArg::Bytes(data)], SHA256_FUEL).unwrap_or_default();
    let mut out = [0u8; 32];
    if bytes.len() == 32 {
        out.copy_from_slice(&bytes);
    }
    out
}

/// Computes the lowercase 64-character hex SHA-256 digest of `data` via self-hosted `std/alloc/sha256`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    call_cli_bytes("sha256_hex", &[WasmArg::Bytes(data)], SHA256_FUEL)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default()
}

/// Computes the OCI-formatted digest string `"sha256:<64-hex>"` of `data`.
#[must_use]
pub fn sha256_digest(data: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(data))
}
