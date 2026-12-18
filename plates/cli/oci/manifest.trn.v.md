# cli/oci/manifest

Self-hosted OCI Distribution Spec v1.1 manifest/config JSON serializer, manifest parser &
digest/namespace validator, and `WWW-Authenticate: Bearer` token URL/response codec,
composing `std/alloc/str_buf`, `std/alloc/sha256`, `std/json/parser`, and `std/core/cursor`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `oci_encode_push_payloads(req_tlv: bytes) -> bytes`

Encodes `PlateOciConfig` JSON and OCI Image Manifest v1.1 JSON (with `sha256:` digests computed
via `std/alloc/sha256`) from `[u32 plate_name, u32 merkle_blake3, u8 has_ep, u32 ep, u8 has_effs, u32 eff_cnt, (u32 eff)*, u32 tar_digest, i64 tar_size, u8 has_comp, u32 comp_digest, i64 comp_size]`.
Returns `[0, u32 cfg_digest, u32 cfg_json, u32 manifest_digest, u32 manifest_json]` or `[1, err_msg]`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

#### Case "empty request returns error"
- req_tlv: b""
- returns: b"\x01oci_encode_push_payloads: truncated request"

### `oci_parse_manifest(raw_json: bytes, fallback_repo: bytes, expected_ref_digest: bytes) -> bytes`

Computes `sha256:` of `raw_json`, enforces `expected_ref_digest` when it starts with `"sha256:"`,
validates RFC 8259 JSON via `std/json/parser`, locates `application/vnd.terrane.plate.v1+tar` and
optional `application/vnd.wasm.component.v1+wasm` layer digests, resolves and validates the Plate
namespace, and normalizes optional `org.terrane.plate.blake3`. Returns
`[0, u32 manifest_digest, u32 plate_name, u32 tar_digest, u8 has_comp, u32 comp_digest, u8 has_ann_b3, u32 ann_b3]`
or `[1, err_msg]`.

- Given `len(raw_json) <= 16777216 and len(fallback_repo) <= 4096 and len(expected_ref_digest) <= 256`
- Returns `len(result) >= 1`

#### Case "invalid json returns error"
- raw_json: "not json"
- fallback_repo: "org/plate"
- expected_ref_digest: "latest"
- returns: b"\x01invalid OCI manifest JSON"

### `oci_parse_token_response(raw_json: bytes) -> bytes`

Parses an OCI Bearer token JSON payload, returning `[0, token_bytes...]` for `"token"` or
`"access_token"` or `[1, err_msg]` on malformed/missing token.

- Given `len(raw_json) <= 1048576`
- Returns `len(result) >= 1`

| raw_json | returns |
| --- | --- |
| "{\"token\":\"abc123\"}" | b"\x00abc123" |
| "{\"access_token\":\"xyz\"}" | b"\x00xyz" |
| "{}" | b"\x01OCI token response missing 'token' / 'access_token'" |
| "{" | b"\x01invalid JSON from OCI token endpoint" |

### `oci_build_token_url(realm: bytes, service: bytes, scope: bytes) -> bytes`

Constructs an RFC 3986 percent-encoded OCI Bearer token request URL from `realm` and optional
`service` / `scope` query parameters.

- Given `len(realm) <= 4096 and len(service) <= 1024 and len(scope) <= 1024`
- Returns `len(result) >= len(realm)`

| realm | service | scope | returns |
| --- | --- | --- | --- |
| "https://auth.example/token" | "ghcr.io" | "repository:org/app:pull" | "https://auth.example/token?service=ghcr.io&scope=repository%3Aorg%2Fapp%3Apull" |
| "https://auth.example/token?v=1" | "" | "repo:a/b:push" | "https://auth.example/token?v=1&scope=repo%3Aa%2Fb%3Apush" |
| "https://auth.example/token" | "" | "" | "https://auth.example/token" |
