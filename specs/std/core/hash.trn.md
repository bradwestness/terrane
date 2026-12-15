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
- Overflow: bv64

## Functions

### `rolling53(src: bytes, start: int, length: int) -> int`

Computes a deterministic 53-bit DJB2-style rolling hash over `src[start..start+length]` (returning `0` if out of range).

#### Contracts
- Returns `0 <= result <= MASK_53`

#### Examples
| src | start | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 5381 |
| "ab" | 0 | 2 | 92356146 |
| "ab" | 1 | 5 | 0 |

#### Property (25 runs, `s`: bytes len `0..=64`)
- `rolling53(s, 0, len(s))` == `rolling53(s, 0, len(s))`
- `rolling53(s, 0, len(s))` >= `0`

### `fnv1a64(src: bytes) -> int`

Computes the 64-bit FNV-1a hash of `src`.

#### Examples
| src | returns |
| --- | --- |
| "" | FNV_OFFSET |
| "a" | -5808556873153909620 |

#### Property (25 runs, `s`: bytes len `0..=64`)
- `fnv1a64(s)` == `fnv1a64(s)`

### `mix53(x: int) -> int`

Applies a fast 53-bit integer avalanche mixer to `x`.

#### Contracts
- Returns `0 <= result <= MASK_53`

#### Examples
| x | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1099511636403 |
