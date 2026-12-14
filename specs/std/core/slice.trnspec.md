# std/core/slice

Pure zero-allocation byte slice equality, prefix matching, and linear byte search.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `bytes_eq(a: bytes, b: bytes) -> bool`

## `starts_with(haystack: bytes, prefix: bytes) -> bool`

## `find_byte(src: bytes, needle: int) -> int`
- Returns `-1 <= result < len(src)`
