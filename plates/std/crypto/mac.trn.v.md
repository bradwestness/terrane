# std/crypto/mac

RFC 2104 HMAC-SHA256 message authentication (`hmac_sha256`, `hmac_sha256_verify`) and RFC 5869
HKDF-SHA256 key derivation (`hkdf_extract`, `hkdf_expand`, `hkdf_sha256`), built on
`std/alloc/sha256` with constant-time tag verification.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 500,000
- Overflow: bv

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
