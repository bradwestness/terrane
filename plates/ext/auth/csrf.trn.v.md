# ext/auth/csrf

HMAC-SHA256 session-bound and double-submit Cross-Site Request Forgery (CSRF) token minting and
constant-time verification (`csrf_mint`, `csrf_mint_with_nonce`, `csrf_verify`,
`csrf_verify_double_submit`).

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/crypto` (allow: `alloc, rng`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Use `csrf_mint` + `csrf_verify` bound to the active session ID and `std/time/clock::now_sec()`; in Pave apps prefer `ext/pave/guard::{csrf_meta_tag, require_csrf}` which integrates automatically with `ext/pave/client`.

## Behavior

### `csrf_mint_with_nonce(secret: bytes, session_id: bytes, nonce16: bytes, now_sec: int) -> bytes`

Deterministic CSRF token minting using a 16-byte `nonce16` and `now_sec` Unix timestamp, returning
`<b64url(nonce16 || issued_be64)>.<b64url(hmac_sha256(secret, "csrf:" || session_id || ":" || payload))>`.
Fails closed (returns empty bytes) if `session_id` is empty or exceeds 4096 bytes.

- Given `len(secret) >= 16 and len(nonce16) == 16`

### `csrf_mint(secret: bytes, session_id: bytes, now_sec: int) -> bytes`

Mints a fresh session-bound HMAC-SHA256 CSRF token using 16 bytes of CSPRNG entropy.

- Given `len(secret) >= 16`

### `csrf_verify(secret: bytes, session_id: bytes, token: bytes, now_sec: int, max_age_sec: int) -> bool`

Verifies a CSRF `token`'s HMAC-SHA256 signature bound to `session_id` in constant time and checks
that its issuance timestamp is not expired (`now_sec - issued <= max_age_sec`) and not more than
60 seconds in the future.

### `csrf_verify_double_submit(cookie_token: bytes, submitted_token: bytes) -> bool`

Performs constant-time double-submit cookie verification, rejecting empty tokens (`len < 16`).
