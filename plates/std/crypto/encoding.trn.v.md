# std/crypto/encoding

Constant-time byte equality (`ct_eq`), explicit buffer zeroization (`zeroize`), hexadecimal,
RFC 4648 Base64, and unpadded Base64URL encoding/decoding primitives.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 250,000
- Overflow: bv

## Behavior

### `ct_eq(a: bytes, b: bytes) -> bool`

Compares `a` and `b` in constant time with respect to byte contents (accumulating XOR differences
across all positions without early exit).

| a | b | returns |
| --- | --- | --- |
| "" | "" | true |
| "secret" | "secret" | true |
| "secret" | "secreT" | false |
| "short" | "shorter" | false |

### `zeroize(data: bytes) -> unit`

Overwrites every byte of `data` in-place with `0`.

### `hex_encode(data: bytes) -> bytes`

Encodes `data` as lowercase hexadecimal ASCII (`2 * len(data)` bytes) for inputs up to 32 MiB.

- Given `len(data) <= 33554432`
- Returns `len(result) == len(data) * 2`

| data | returns |
| --- | --- |
| "" | "" |
| "abc" | "616263" |
| b"\x00\x0f\xa5\xff" | "000fa5ff" |

### `hex_decode(hex: bytes) -> bytes`

Decodes hexadecimal ASCII (uppercase or lowercase) to raw bytes; returns empty bytes if `hex`
has odd length or contains any non-hexadecimal character.

| hex | returns |
| --- | --- |
| "" | "" |
| "616263" | "abc" |
| "000FA5ff" | b"\x00\x0f\xa5\xff" |
| "abc" | "" |
| "zz" | "" |

### `b64_encode(data: bytes) -> bytes`

Encodes `data` using standard RFC 4648 Base64 with `=` padding.

| data | returns |
| --- | --- |
| "" | "" |
| "f" | "Zg==" |
| "fo" | "Zm8=" |
| "foo" | "Zm9v" |
| "foob" | "Zm9vYg==" |
| "fooba" | "Zm9vYmE=" |
| "foobar" | "Zm9vYmFy" |

### `b64_is_valid(src: bytes) -> bool`

Returns `true` iff `src` is a valid standard RFC 4648 Base64 string (with or without `=` padding)
with canonical zero trailing bits.

| src | returns |
| --- | --- |
| "" | true |
| "Zm9vYmFy" | true |
| "Zg==" | true |
| "Zg" | true |
| "Z" | false |
| "Zg===" | false |
| "Zh==" | false |
| "Zm9v!" | false |

### `b64_decode(src: bytes) -> bytes`

Decodes standard RFC 4648 Base64 (accepting optional `=` padding); returns empty bytes on
invalid input.

| src | returns |
| --- | --- |
| "" | "" |
| "Zg==" | "f" |
| "Zm8=" | "fo" |
| "Zm9v" | "foo" |
| "Zm9vYg==" | "foob" |
| "Zm9vYmE=" | "fooba" |
| "Zm9vYmFy" | "foobar" |
| "Zg" | "f" |

### `b64url_encode(data: bytes) -> bytes`

Encodes `data` using RFC 4648 Section 5 Base64URL without `=` padding (`-` and `_`).

| data | returns |
| --- | --- |
| "" | "" |
| "f" | "Zg" |
| "fo" | "Zm8" |
| "foobar" | "Zm9vYmFy" |
| b"\xfb\xff\xfe" | "-__-" |

### `b64url_is_valid(src: bytes) -> bool`

Returns `true` iff `src` is a valid unpadded RFC 4648 Section 5 Base64URL string with canonical
zero trailing bits.

| src | returns |
| --- | --- |
| "" | true |
| "-__-" | true |
| "Zg" | true |
| "Zg==" | false |
| "Z" | false |
| "Zh" | false |
| "a+b/" | false |

### `b64url_decode(src: bytes) -> bytes`

Decodes unpadded RFC 4648 Section 5 Base64URL; returns empty bytes on invalid input.

| src | returns |
| --- | --- |
| "" | "" |
| "Zg" | "f" |
| "Zm8" | "fo" |
| "Zm9vYmFy" | "foobar" |
| "-__-" | b"\xfb\xff\xfe" |
