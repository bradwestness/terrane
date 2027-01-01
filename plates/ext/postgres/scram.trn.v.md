# ext/postgres/scram

Pure, Z3-verified **RFC 5802 / RFC 7677 `SCRAM-SHA-256`** SASL authentication state machine
(`Only: alloc`) built on `std/crypto/kdf::pbkdf2_hmac_sha256`, `std/crypto/mac::hmac_sha256`,
`std/alloc/sha256::sha256_digest`, and constant-time `std/crypto/encoding::ct_eq`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Behavior

### `scram_client_first_bare(nonce: bytes) -> bytes`

Returns `"n=,r=" + nonce` (the bare client-first-message used in `AuthMessage`).

### `scram_client_first(nonce: bytes) -> bytes`

Returns the GS2-headered client-first-message `"n,,n=,r=" + nonce`.

### `scram_compute_final(password: bytes, client_first_bare: bytes, server_first: bytes) -> ScramFinal`

Parses `r=<full_nonce>,s=<b64_salt>,i=<iters>` from `server_first`, validates that `full_nonce`
strictly extends the client nonce from `client_first_bare` (non-empty server nonce suffix) and
`4096 <= iters <= 200000` (RFC 7677), derives `SaltedPassword` via PBKDF2-HMAC-SHA256, computes
`ClientProof = ClientKey XOR ClientSignature` and `ExpectedServerSig`, and returns `client_final`
(`"c=biws,r=<full_nonce>,p=<b64_proof>"`) plus `expected_server_sig_b64`.

### `scram_verify_server_final(server_final: bytes, expected_sig_b64: bytes) -> bool`

Extracts `v=<b64_sig>` from `server_final` and compares it against `expected_sig_b64` in constant
time via `std/crypto/encoding::ct_eq`.
