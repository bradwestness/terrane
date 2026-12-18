# cli/oci/registry

Self-hosted OCI Distribution Spec v1.1 push & pull protocol client over Terrane's
capability-confined `(host http.request ...)` primitive. Handles HTTP/HTTPS response parsing,
cross-origin-safe redirects, `WWW-Authenticate: Bearer` token exchange, resumable blob upload
initiation (`HEAD` / `POST` / `PUT`), manifest upload/download, and SHA-256 blob integrity
verification via `std/alloc/sha256`, `cli/http/client`, and `cli/oci/manifest`.

## Permissions
- Only: `alloc, http`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/http` (allow: `alloc`)
- `cli/oci` (allow: `alloc, http`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `oci_push_remote(req_tlv: bytes) -> bytes`

Executes the OCI v1.1 push workflow (config/tar/optional-component blob uploads + manifest PUT
with automatic Bearer token exchange and redirect following).
Input TLV: `[u32 scheme, u32 registry, u32 repo, u32 reference, u32 auth_token, u32 plate_name, u32 merkle_blake3, u8 has_ep, u32 ep, u8 has_effs, u32 eff_cnt, (u32 eff)*, u32 tar_bytes, u8 has_comp, u32 comp_bytes]`.
Returns `[0, u32 manifest_digest]` or `[1, err_msg]`.

- Given `len(req_tlv) <= 67108864`
- Returns `len(result) >= 1`

#### Case "empty push request returns error"
- req_tlv: b""
- returns: b"\x01oci_push_remote: truncated request"

### `oci_pull_remote(req_tlv: bytes) -> bytes`

Executes the OCI v1.1 pull workflow (manifest GET + JSON/digest validation + SHA-256 verified
tar and optional component blob downloads with Bearer token exchange and redirect following).
Input TLV: `[u32 scheme, u32 registry, u32 repo, u32 reference, u32 auth_token]`.
Returns `[0, u32 manifest_digest, u32 plate_name, u8 has_ann, u32 ann_blake3, u32 tar_bytes, u8 has_comp, u32 comp_bytes]` or `[1, err_msg]`.

- Given `len(req_tlv) <= 65536`
- Returns `len(result) >= 1`

#### Case "empty pull request returns error"
- req_tlv: b""
- returns: b"\x01oci_pull_remote: truncated request"
