# std/core/hash

Pure zero-allocation deterministic hashing primitives (`rolling53`, `fnv1a64`, `mix53`).

## Permissions
- Only: none

## Constants
- `MASK_53 = 9007199254740991`
- `FNV_OFFSET = -3750763034362895579`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `rolling53(src: bytes, start: int, length: int) -> int`
- Returns `0 <= result <= MASK_53`

### Examples
| src | start | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 5381 |
| "ab" | 0 | 2 | 92356146 |
| "ab" | 1 | 5 | 0 |

## `fnv1a64(src: bytes) -> int`

### Examples
| src | returns |
| --- | --- |
| "" | FNV_OFFSET |
| "a" | -5808556873153909620 |

## `mix53(x: int) -> int`
- Returns `0 <= result <= MASK_53`

### Examples
| x | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1099511636403 |
