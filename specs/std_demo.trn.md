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

## `frame_message(msg: bytes) -> bytes`
- Returns `len(result) == len(msg) + 2`

## `encoded_uleb_size(v: int) -> int`
- Returns `1 <= result <= 10`

### Examples
| v | returns |
| --- | --- |
| 0 | 1 |
| 127 | 1 |
| 128 | 2 |
| 16384 | 3 |

## `salted_hash(x: int, salt: int) -> int`
- Returns `0 <= result <= 9007199254740991`

### Examples
| x | salt | returns |
| --- | --- | --- |
| 0 | 0 | 0 |
| 1 | 0 | 1099511636403 |
| 42 | 42 | 0 |

## `is_terrane_utf8(src: bytes) -> bool`
