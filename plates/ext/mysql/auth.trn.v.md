# ext/mysql/auth

Pure-Terrane, Z3-verified MySQL / MariaDB / TiDB authentication scramble primitives
(`Only: alloc`): `caching_sha2_password` (SHA-256 fast-auth scramble), `mysql_native_password`
(FIPS 180-4 SHA-1 scramble), and plugin dispatch (`mysql_auth_response`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `caching_sha2_scramble(password: bytes, nonce: bytes) -> bytes`
Computes the 32-byte MySQL 8.0+ `caching_sha2_password` fast-auth scramble
`XOR(SHA256(password), SHA256(SHA256(SHA256(password)) || nonce))`, or `""` when `password` is
empty.
- When `len(password) == 0`, returns `len(result) == 0`
- When `len(password) > 0`, returns `len(result) == 32`

| password | nonce | returns |
| --- | --- | --- |
| "" | "12345678901234567890" | "" |
| "secret" | "12345678901234567890" | b"\x51\xec\xd6\xde\xdb\xd3\x4d\x54\x45\xc0\xa1\x90\xd4\xf5\x1a\xcf\x0d\x23\xb9\x4d\xb6\x6c\x91\xf3\xf7\x89\xfa\xa9\x19\x37\x51\xcd" |

### `mysql_native_scramble(password: bytes, nonce: bytes) -> bytes`
Computes the 20-byte MySQL / MariaDB `mysql_native_password` scramble
`XOR(SHA1(password), SHA1(nonce || SHA1(SHA1(password))))`, or `""` when `password` is empty.
- When `len(password) == 0`, returns `len(result) == 0`
- When `len(password) > 0`, returns `len(result) == 20`

| password | nonce | returns |
| --- | --- | --- |
| "" | "12345678901234567890" | "" |
| "secret" | "12345678901234567890" | b"\x0f\x8b\x90\x33\xe0\x89\x7c\x0a\x83\x38\xeb\xe3\xde\xa9\x01\x0d\xda\x47\xab\x56" |

### `mysql_auth_response(plugin: bytes, password: bytes, nonce: bytes, use_tls: bool) -> bytes`
Computes the authentication response bytes for `plugin` (`"caching_sha2_password"`,
`"mysql_native_password"`, or `"mysql_clear_password"` when `use_tls == true`). Fails closed
(`""`) for unknown plugins or cleartext `"mysql_clear_password"` without TLS.

| plugin | password | nonce | use_tls | returns |
| --- | --- | --- | --- | --- |
| "caching_sha2_password" | "secret" | "12345678901234567890" | false | b"\x51\xec\xd6\xde\xdb\xd3\x4d\x54\x45\xc0\xa1\x90\xd4\xf5\x1a\xcf\x0d\x23\xb9\x4d\xb6\x6c\x91\xf3\xf7\x89\xfa\xa9\x19\x37\x51\xcd" |
| "mysql_native_password" | "secret" | "12345678901234567890" | false | b"\x0f\x8b\x90\x33\xe0\x89\x7c\x0a\x83\x38\xeb\xe3\xde\xa9\x01\x0d\xda\x47\xab\x56" |
| "mysql_clear_password" | "pw" | "12345678901234567890" | true | "pw\x00" |
| "mysql_clear_password" | "pw" | "12345678901234567890" | false | "" |
| "unknown_plugin" | "pw" | "12345678901234567890" | true | "" |
