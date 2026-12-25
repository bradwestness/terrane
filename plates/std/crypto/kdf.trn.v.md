# std/crypto/kdf

RFC 7693 BLAKE2b (`blake2b`), RFC 2898 PBKDF2-HMAC-SHA256 (`pbkdf2_hmac_sha256`), RFC 9106
Argon2id (`argon2id_raw`), and PHC-formatted password hashing and constant-time verification
(`password_hash_pbkdf2`, `password_hash_argon2id`, `password_verify`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 750,000
- Overflow: bv

## Guidance
- HKDF-SHA256, PBKDF2-SHA256, and Argon2id key derivation; for user password hashing in web apps prefer `ext/pave/guard::{hash_password_argon2id, verify_password}` which handles CSPRNG salting and PHC string formatting.

## Behavior

### `blake2b(data: bytes, out_len: int) -> bytes`

Computes an unkeyed RFC 7693 BLAKE2b digest of `data` with output length `out_len` (`1 <= out_len <= 64`).

- Given `1 <= out_len <= 64`
- Returns `len(result) == out_len`

| data | out_len | returns |
| --- | --- | --- |
| "abc" | 32 | b"\xbd\xdd\x81\x3c\x63\x42\x39\x72\x31\x71\xef\x3f\xee\x98\x57\x9b\x94\x96\x4e\x3b\xb1\xcb\x3e\x42\x72\x62\xc8\xc0\x68\xd5\x23\x19" |

### `pbkdf2_hmac_sha256(password: bytes, salt: bytes, iterations: int, dk_len: int) -> bytes`

Derives `dk_len` bytes (`1 <= dk_len <= 1024`) from `password` and `salt` using RFC 2898
PBKDF2-HMAC-SHA256 with `iterations` (`1 <= iterations <= 10000000`).

- Given `1 <= iterations <= 10000000 and 1 <= dk_len <= 1024`
- Returns `len(result) == dk_len`

| password | salt | iterations | dk_len | returns |
| --- | --- | --- | --- | --- |
| "password" | "salt" | 1 | 32 | b"\x12\x0f\xb6\xcf\xfc\xf8\xb3\x2c\x43\xe7\x22\x52\x56\xc4\xf8\x37\xa8\x65\x48\xc9\x2c\xcc\x35\x48\x08\x05\x98\x7c\xb7\x0b\xe1\x7b" |

### `argon2id_raw(password: bytes, salt: bytes, t_cost: int, m_cost_kib: int, lanes: int, tag_len: int) -> bytes`

Computes an RFC 9106 Argon2id (v=19) key of length `tag_len` (`4 <= tag_len <= 64`) with
time cost `t_cost` (`1 <= t_cost <= 64`), memory cost `m_cost_kib` (`8 <= m_cost_kib <= 65536`),
and parallelism `lanes` (`1 <= lanes <= 8`, `m_cost_kib >= 8 * lanes`).

- Given `1 <= t_cost <= 64 and 1 <= lanes <= 8 and 8 * lanes <= m_cost_kib <= 65536 and 4 <= tag_len <= 64`
- Returns `len(result) == tag_len`

### `password_hash_pbkdf2(password: bytes, salt: bytes, iterations: int) -> bytes`

Formats a PHC password hash `$pbkdf2-sha256$i=<iterations>$<b64_salt>$<b64_dk32>`.

- Given `1 <= iterations <= 10000000 and 8 <= len(salt) <= 64`

### `password_hash_argon2id(password: bytes, salt: bytes, t_cost: int, m_cost_kib: int, lanes: int) -> bytes`

Formats a PHC password hash `$argon2id$v=19$m=<m>,t=<t>,p=<p>$<b64_salt>$<b64_tag32>`.

- Given `1 <= t_cost <= 64 and 1 <= lanes <= 8 and 8 * lanes <= m_cost_kib <= 65536 and 8 <= len(salt) <= 64`

### `password_verify(password: bytes, phc_hash: bytes) -> bool`

Parses a PHC `$argon2id$v=19$...` or `$pbkdf2-sha256$i=...` string, enforces safe parameter
ceilings, recomputes the derived key, and verifies it in constant time.
