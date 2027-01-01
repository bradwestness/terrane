# ext/auth/session

Signed and authenticated-encrypted HTTP cookie sessions built on HKDF-SHA256 key derivation and
RFC 8439 ChaCha20-Poly1305 AEAD, supporting zero-downtime key rotation, AAD cookie-name binding,
server-side expiration enforcement, hardened `Set-Cookie` formatting (`HttpOnly; Secure;
SameSite=Lax`), and `Cookie` request header extraction.

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- HKDF + ChaCha20-Poly1305 AEAD stateless cookie sessions. Prefer `session_open_rotated` (supporting zero-downtime key rotation) and zero-copy `cookie_value(cookie_hdr, name)` with `std/time/clock::now_sec()`.

## Behavior

### `session_seal_with_nonce(key: bytes, nonce12: bytes, cookie_name: bytes, payload: bytes, now_sec: int, ttl_sec: int) -> bytes`

Deterministic session sealing helper (using caller-supplied 12-byte `nonce12`) that derives a
domain-separated 32-byte ChaCha20-Poly1305 subkey via HKDF-SHA256, binds `cookie_name` and expiry
timestamp in AAD, and returns a Base64URL-encoded encrypted session cookie token.

- Given `len(key) >= 16 and len(nonce12) == 12 and ttl_sec > 0 and len(payload) <= 3072`

### `session_seal(key: bytes, cookie_name: bytes, payload: bytes, now_sec: int, ttl_sec: int) -> bytes`

Draws a fresh 12-byte CSPRNG nonce and seals `payload` into a Base64URL authenticated-encrypted
cookie token expiring at `now_sec + ttl_sec`.

- Given `len(key) >= 16 and ttl_sec > 0 and len(payload) <= 3072`

### `session_open(key: bytes, cookie_name: bytes, token: bytes, now_sec: int) -> SessionResult`

Authenticates and decrypts a sealed session cookie `token` bound to `cookie_name` under `key`,
rejecting tampered ciphertexts, mismatched cookie names, and expired tokens (`now_sec > exp_sec`).

### `session_open_rotated(primary_key: bytes, fallback_key: bytes, cookie_name: bytes, token: bytes, now_sec: int) -> SessionResult`

Tries `session_open` with `primary_key` and falls back to `fallback_key` (if non-empty) to
support zero-downtime session key rotation.

### `session_set_cookie_header(cookie_name: bytes, token: bytes, path: bytes, max_age_sec: int, secure: bool, same_site: bytes) -> bytes`

Builds a dynamically sized, sanitized `Set-Cookie` header value (`<name>=<token>; Path=<path>;
Max-Age=<n>; HttpOnly[; Secure]; SameSite=<Lax|Strict|None>`), validating `cookie_name` against
RFC 6265 token characters (returning `""` if invalid) and stripping control/semicolon bytes without
ever truncating security flags.

### `session_clear_cookie_header(cookie_name: bytes, path: bytes, secure: bool) -> bytes`

Builds a `Set-Cookie` header value that immediately clears `cookie_name` (`Max-Age=0`).

### `cookie_value(cookie_header: bytes, cookie_name: bytes) -> bytes`

Zero-copy extractor locating `cookie_name` inside a raw HTTP `Cookie` header value (e.g. from
`ext/http/app::req_header_bytes(req, "cookie")`), returning a `bytes` subslice or empty bytes if
absent.

| cookie_header | cookie_name | returns |
| --- | --- | --- |
| "a=1; __notes_sid=tok123; theme=dark" | "__notes_sid" | "tok123" |
| "a=1; b=2" | "missing" | "" |

### `cookie_get(req_headers: bytes, cookie_name: bytes) -> bytes`

Extracts the value of `cookie_name` across all `Cookie:` header lines inside normalized
`req_headers`, returning empty bytes if absent.
