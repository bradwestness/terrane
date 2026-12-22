# examples/std_demo

Demonstrates importing the `std` meta-plate in one line (`std/core` + `std/alloc`),
automatic call-graph tree-shaking, capability attenuation, and modular Z3 contract verification.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 2 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## Behavior

### `frame_message(msg: bytes) -> bytes`

Wraps `msg` with a 2-byte framing header/trailer using `std/alloc/byte_buf`.

- Given `len(msg) <= 67108862`
- Returns `len(result) == len(msg) + 2`

### `encoded_uleb_size(v: int) -> int`

Computes the ULEB128 encoded byte length of `v` via `std/alloc/leb128`.

- Returns `1 <= result <= 10`

| v | returns |
| --- | --- |
| 0 | 1 |
| 127 | 1 |
| 128 | 2 |
| 16384 | 3 |

### `salted_hash(x: int, salt: int) -> int`

Computes a deterministic 53-bit salted hash via `std/core/hash`.

- Returns `0 <= result <= 9007199254740991`

| x | salt | returns |
| --- | --- | --- |
| 0 | 0 | 0 |
| 1 | 0 | 1099511636403 |
| 42 | 42 | 0 |

### `is_terrane_utf8(src: bytes) -> bool`

Validates that `src` is well-formed UTF-8 via `std/core/utf8`.

| src | returns |
| --- | --- |
| `"terrane:ok"` | true |
| `"Terrane"` | false |
| `b"\xFF\xFE"` | false |
