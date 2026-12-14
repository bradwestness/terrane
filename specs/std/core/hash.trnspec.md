# std/core/hash

Pure zero-allocation deterministic hashing primitives (`rolling53`, `fnv1a64`, `mix53`).

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `rolling53(src: bytes, start: int, length: int) -> int`
- Returns `0 <= result <= 9007199254740991`

## `fnv1a64(src: bytes) -> int`

## `mix53(x: int) -> int`
- Returns `0 <= result <= 9007199254740991`

### Examples
| x | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1099511636403 |
