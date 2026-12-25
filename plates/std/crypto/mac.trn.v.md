# std/crypto/mac

RFC 2104 HMAC-SHA256 / HMAC-SHA384 message authentication (`hmac_sha256`, `hmac_sha256_verify`,
`hmac_sha384`, `hmac_sha384_verify`) and RFC 5869 HKDF-SHA256 / HKDF-SHA384 key derivation
(`hkdf_extract`, `hkdf_expand`, `hkdf_sha256`, `hkdf_extract_sha384`, `hkdf_expand_sha384`,
`hkdf_sha384`), built on `std/alloc/sha256` and `std/crypto/sha512` with constant-time tag
verification.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 500,000
- Overflow: bv

## Guidance
- Pure `Only: alloc` HMAC-SHA256 and constant-time equality (`ct_eq`); ALWAYS use `ct_eq` (never `bytes_eq`) when comparing secrets, HMACs, Bearer tokens, or CSRF tokens.

## Behavior

### `hmac_sha256(key: bytes, data: bytes) -> bytes`

Computes the 32-byte RFC 2104 HMAC-SHA256 authentication code of `data` under `key`.

- Returns `len(result) == 32`

| key | data | returns |
| --- | --- | --- |
| "Jefe" | "what do ya want for nothing?" | b"\x5b\xdc\xc1\x46\xbf\x60\x75\x4e\x6a\x04\x24\x26\x08\x95\x75\xc7\x5a\x00\x3f\x08\x9d\x27\x39\x83\x9d\xec\x58\xb9\x64\xec\x38\x43" |
| "" | "" | b"\xb6\x13\x67\x9a\x08\x14\xd9\xec\x77\x2f\x95\xd7\x78\xc3\x5f\xc5\xff\x16\x97\xc4\x93\x71\x56\x53\xc6\xc7\x12\x14\x42\x92\xc5\xad" |

### `hmac_sha256_verify(key: bytes, data: bytes, expected_mac: bytes) -> bool`

Computes `hmac_sha256(key, data)` and compares it against `expected_mac` in constant time.

| key | data | expected_mac | returns |
| --- | --- | --- | --- |
| "Jefe" | "what do ya want for nothing?" | b"\x5b\xdc\xc1\x46\xbf\x60\x75\x4e\x6a\x04\x24\x26\x08\x95\x75\xc7\x5a\x00\x3f\x08\x9d\x27\x39\x83\x9d\xec\x58\xb9\x64\xec\x38\x43" | true |
| "Jefe" | "what do ya want for nothing?" | b"\x00\xdc\xc1\x46\xbf\x60\x75\x4e\x6a\x04\x24\x26\x08\x95\x75\xc7\x5a\x00\x3f\x08\x9d\x27\x39\x83\x9d\xec\x58\xb9\x64\xec\x38\x43" | false |

### `hkdf_extract(salt: bytes, ikm: bytes) -> bytes`

RFC 5869 HKDF-Extract using SHA-256 (`HMAC-SHA256(salt_or_32_zeros, ikm)`), returning a 32-byte PRK.

- Returns `len(result) == 32`

### `hkdf_expand(prk: bytes, info: bytes, out_len: int) -> bytes`

RFC 5869 HKDF-Expand using SHA-256, deriving `out_len` bytes (`0 <= out_len <= 8160`).

- Given `0 <= out_len <= 8160`
- Returns `len(result) == out_len`

### `hkdf_sha256(salt: bytes, ikm: bytes, info: bytes, out_len: int) -> bytes`

One-shot RFC 5869 HKDF-SHA256 (Extract then Expand), deriving `out_len` bytes (`0 <= out_len <= 8160`).

- Given `0 <= out_len <= 8160`
- Returns `len(result) == out_len`

### `hmac_sha384(key: bytes, data: bytes) -> bytes`

Computes the 48-byte RFC 2104 / RFC 4231 HMAC-SHA384 authentication code of `data` under `key`.

- Returns `len(result) == 48`

| key | data | returns |
| --- | --- | --- |
| "Jefe" | "what do ya want for nothing?" | b"\xaf\x45\xd2\xe3\x76\x48\x40\x31\x61\x7f\x78\xd2\xb5\x8a\x6b\x1b\x9c\x7e\xf4\x64\xf5\xa0\x1b\x47\xe4\x2e\xc3\x73\x63\x22\x44\x5e\x8e\x22\x40\xca\x5e\x69\xe2\xc7\x8b\x32\x39\xec\xfa\xb2\x16\x49" |
| "" | "" | b"\x6c\x1f\x2e\xe9\x38\xfa\xd2\xe2\x4b\xd9\x12\x98\x47\x43\x82\xca\x21\x8c\x75\xdb\x3d\x83\xe1\x14\xb3\xd4\x36\x77\x76\xd1\x4d\x35\x51\x28\x9e\x75\xe8\x20\x9c\xd4\xb7\x92\x30\x28\x40\x23\x4a\xdc" |

### `hmac_sha384_verify(key: bytes, data: bytes, expected_mac: bytes) -> bool`

Computes `hmac_sha384(key, data)` and compares it against `expected_mac` in constant time.

| key | data | expected_mac | returns |
| --- | --- | --- | --- |
| "Jefe" | "what do ya want for nothing?" | b"\xaf\x45\xd2\xe3\x76\x48\x40\x31\x61\x7f\x78\xd2\xb5\x8a\x6b\x1b\x9c\x7e\xf4\x64\xf5\xa0\x1b\x47\xe4\x2e\xc3\x73\x63\x22\x44\x5e\x8e\x22\x40\xca\x5e\x69\xe2\xc7\x8b\x32\x39\xec\xfa\xb2\x16\x49" | true |
| "Jefe" | "what do ya want for nothing?" | b"\x00\x45\xd2\xe3\x76\x48\x40\x31\x61\x7f\x78\xd2\xb5\x8a\x6b\x1b\x9c\x7e\xf4\x64\xf5\xa0\x1b\x47\xe4\x2e\xc3\x73\x63\x22\x44\x5e\x8e\x22\x40\xca\x5e\x69\xe2\xc7\x8b\x32\x39\xec\xfa\xb2\x16\x49" | false |

### `hkdf_extract_sha384(salt: bytes, ikm: bytes) -> bytes`

RFC 5869 HKDF-Extract using SHA-384 (`HMAC-SHA384(salt_or_48_zeros, ikm)`), returning a 48-byte PRK.

- Returns `len(result) == 48`

### `hkdf_expand_sha384(prk: bytes, info: bytes, out_len: int) -> bytes`

RFC 5869 HKDF-Expand using SHA-384, deriving `out_len` bytes (`0 <= out_len <= 12240`).

- Given `0 <= out_len <= 12240`
- Returns `len(result) == out_len`

### `hkdf_sha384(salt: bytes, ikm: bytes, info: bytes, out_len: int) -> bytes`

One-shot RFC 5869 HKDF-SHA384 (Extract then Expand), deriving `out_len` bytes (`0 <= out_len <= 12240`).

- Given `0 <= out_len <= 12240`
- Returns `len(result) == out_len`
