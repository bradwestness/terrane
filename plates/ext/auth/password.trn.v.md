# ext/auth/password

OWASP-default, CSPRNG-salted Argon2id and PBKDF2-HMAC-SHA256 password hashing (`Only: alloc, rng`)
built on `std/crypto/kdf` and `std/crypto/rand`, with PHC string encoding (`$argon2id$v=19$...`,
`$pbkdf2-sha256$i=...`), constant-time verification, and transparent rehash policy checks.

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)

## Constants
- `ARGON2ID_DEFAULT_T = 2`
- `ARGON2ID_DEFAULT_M_KIB = 19456`
- `ARGON2ID_DEFAULT_P = 1`
- `PBKDF2_DEFAULT_ITERS = 600000`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `auth_password_hash_argon2id` for new user passwords (OWASP `m=19456 KiB, t=2, p=1` with fresh 16-byte CSPRNG salt), `auth_password_verify` for login, and `auth_password_needs_rehash` to upgrade legacy PBKDF2 or lower-cost Argon2id hashes on successful login.

## Behavior

### `auth_password_hash_argon2id_params(password: bytes, t_cost: int, m_cost_kib: int, lanes: int) -> bytes`

Generates a fresh 16-byte CSPRNG salt and computes a PHC-formatted Argon2id (`v=19`) password hash
with clamped parameters (`1 <= t_cost <= 64`, `1 <= lanes <= 8`, `8 * lanes <= m_cost_kib <= 65536`;
non-positive inputs `<= 0` default to OWASP values `t=2, m=19456, p=1`).

- Returns `len(result) >= 24`
- Unchecked: `uses CSPRNG salt via std/crypto/rand and std/crypto/kdf::password_hash_argon2id`

### `auth_password_hash_argon2id(password: bytes) -> bytes`

Hashes `password` with OWASP-recommended Argon2id defaults (`m=19456 KiB, t=2, p=1`) and a fresh
16-byte CSPRNG salt, returning a PHC `$argon2id$v=19$...` string.

- Returns `len(result) >= 24`
- Unchecked: `uses CSPRNG salt via std/crypto/rand`

### `auth_password_hash_pbkdf2(password: bytes, iterations: int) -> bytes`

Generates a fresh 16-byte CSPRNG salt and computes a PHC-formatted PBKDF2-HMAC-SHA256 hash
(`$pbkdf2-sha256$i=...`), clamping `iterations` to `1000..=10000000` (defaulting to `600000` when
`iterations <= 0`).

- Returns `len(result) >= 24`
- Unchecked: `uses CSPRNG salt via std/crypto/rand`

### `auth_password_verify(password: bytes, phc_hash: bytes) -> bool`

Verifies `password` against a PHC `$argon2id$v=19$...` or `$pbkdf2-sha256$i=...` string in
constant time via `std/crypto/kdf::password_verify`.

- Unchecked: `delegates constant-time PHC verification to std/crypto/kdf::password_verify`

### `auth_password_needs_rehash(phc_hash: bytes, min_m_kib: int, min_t: int) -> bool`

Returns `true` if `phc_hash` should be transparently rehashed on next successful login: any
non-Argon2id hash (such as `$pbkdf2-sha256$...`), any malformed parameter block, or any Argon2id
hash whose memory cost `m < min_m_kib` or time cost `t < min_t`.

| phc_hash | min_m_kib | min_t | returns |
| --- | --- | --- | --- |
| "$pbkdf2-sha256$i=10000$aa$bb" | 19456 | 2 | true |
| "$argon2id$v=19$m=19456,t=2,p=1$aa$bb" | 19456 | 2 | false |
| "$argon2id$v=19$m=4096,t=2,p=1$aa$bb" | 19456 | 2 | true |
| "$argon2id$v=19$m=19456,t=1,p=1$aa$bb" | 19456 | 2 | true |
