# ext/auth/totp

RFC 4648 Base32 encoding/decoding, RFC 6238 TOTP 2FA (SHA-1 authenticator-app standard & SHA-256)
with constant-time skew-window verification and `otpauth://` QR provisioning URIs, plus prefixed
SHA-256 hashed API key generation & verification (`trn_live_...`, `Only: alloc, rng`).

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `totp_generate_secret(20)` + `totp_otpauth_uri(issuer, account, secret, 30, 6)` for 2FA enrollment, and `totp_verify(secret, user_code, now_sec, 30, 1)` for constant-time verification with +/- 1 step clock-skew tolerance.
- Call `api_key_generate("trn_live")` to issue a one-time API key: display `pair.token` once, store `pair.key_id` + `pair.key_hash`, and authenticate requests with `api_key_verify(presented, stored_hash)`.

## Behavior

### `base32_encode(data: bytes) -> bytes`

Encodes `data` into unpadded uppercase RFC 4648 Base32 (`A-Z`, `2-7`).

| data | returns |
| --- | --- |
| "" | "" |
| "f" | "MY" |
| "fo" | "MZXQ" |
| "foo" | "MZXW6" |
| "foobar" | "MZXW6YTBOI" |
| "12345678901234567890" | "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" |

### `base32_decode(src: bytes) -> bytes`

Decodes canonical RFC 4648 Base32 (`A-Z`, case-insensitive, ignoring visual spaces/`-` and optional
trailing `=` padding), returning empty bytes on invalid characters, mid-string `=`, invalid unpadded
lengths (`1/3/6 mod 8`), or non-zero trailing pad bits.

| src | returns |
| --- | --- |
| "" | "" |
| "MZXW6YTBOI" | "foobar" |
| "mzxw6ytboi======" | "foobar" |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "12345678901234567890" |
| "BAD!1" | "" |

### `totp_generate_secret(num_bytes: int) -> bytes`

Generates a CSPRNG TOTP secret from `num_bytes` (clamped to `10..=64`, default `20`) encoded as
unpadded uppercase RFC 4648 Base32.

- Returns `len(result) >= 16`
- Unchecked: `uses CSPRNG via std/crypto/rand`

### `totp_code(secret_b32: bytes, unix_sec: int, period: int, digits: int) -> bytes`

Computes the RFC 6238 HMAC-SHA1 TOTP code (`digits` clamped to `6..=8`, `period` clamped to
`1..=300`, defaulting to `30` when `period <= 0`) at `unix_sec >= 0`. Returns empty bytes when
`secret_b32` is empty or invalid Base32.

| secret_b32 | unix_sec | period | digits | returns |
| --- | --- | --- | --- | --- |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | 59 | 30 | 8 | "94287082" |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | 59 | 30 | 6 | "287082" |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | 1111111109 | 30 | 8 | "07081804" |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | 1234567890 | 30 | 8 | "89005924" |

### `totp_verify(secret_b32: bytes, code: bytes, unix_sec: int, period: int, skew_steps: int) -> bool`

Verifies a 6-to-8 ASCII-digit TOTP `code` against `secret_b32` across `[step - skew ..= step + skew]`
(`skew_steps` clamped to `0..=5`, rejecting `unix_sec < 0` or `unix_sec > 4000000000000`) using
constant-time byte comparisons across every step in the window. Prefer `totp_verify_step` to enforce
an explicit expected digit count and monotonic RFC 6238 §5.2 replay protection.

| secret_b32 | code | unix_sec | period | skew_steps | returns |
| --- | --- | --- | --- | --- | --- |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 59 | 30 | 1 | true |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 89 | 30 | 1 | true |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 120 | 30 | 1 | false |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "000000" | 59 | 30 | 1 | false |

### `totp_verify_step(secret_b32: bytes, code: bytes, unix_sec: int, period: int, expected_digits: int, skew_steps: int, last_accepted_step: int) -> int`

Verifies a TOTP `code` strictly pinned to `expected_digits` (`6..=8`) across
`[step - skew ..= step + skew]` in constant time, rejecting timestamps outside `0..=4000000000000`
and any matched step `<= last_accepted_step` (RFC 6238 §5.2 replay protection). Returns the matched
time step `>= 0` on success, or `-1` on mismatch/replay.

| secret_b32 | code | unix_sec | period | expected_digits | skew_steps | last_accepted_step | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 59 | 30 | 6 | 1 | -1 | 1 |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 59 | 30 | 6 | 1 | 1 | -1 |
| "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" | "287082" | 59 | 30 | 8 | 1 | -1 | -1 |

### `totp_otpauth_uri(issuer: bytes, account: bytes, secret_b32: bytes, period: int, digits: int) -> bytes`

Builds a URL-encoded `otpauth://totp/<issuer>:<account>?secret=...&issuer=...&period=...&digits=...`
provisioning URI compatible with Google Authenticator, 1Password, Authy, and Apple Passwords.

- Returns `len(result) >= 24`

### `api_key_hash(token: bytes) -> bytes`

Computes the 64-character lowercase hexadecimal SHA-256 digest of a raw API key `token`.

- Returns `len(result) == 64`

### `api_key_prefix_id(token: bytes) -> bytes`

Extracts the public lookup prefix `<prefix>_<key_id>` before the final `_` secret segment (or `""`
when malformed).

| token | returns |
| --- | --- |
| "trn_live_abcd1234_secretpayload" | "trn_live_abcd1234" |
| "nodelim" | "" |

### `api_key_generate(prefix: bytes) -> ApiKeyPair`

Generates a CSPRNG prefixed API key (`<prefix>_<8-hex key_id>_<52-char Base32 secret>`,
defaulting prefix to `"trn_live"` when empty, with an underscore-free secret so `api_key_prefix_id`
never collides), returning `ApiKeyPair { token, key_id, key_hash }`.

- Unchecked: `uses CSPRNG via std/crypto/rand`

### `api_key_verify(token: bytes, expected_hash: bytes) -> bool`

Hashes `token` with SHA-256 and compares it against `expected_hash` in constant time, rejecting
empty tokens or non-64-byte hashes.

| token | expected_hash | returns |
| --- | --- | --- |
| "abc" | "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" | true |
| "" | "0000000000000000000000000000000000000000000000000000000000000000" | false |
| "trn_live_abc_123" | "short" | false |
