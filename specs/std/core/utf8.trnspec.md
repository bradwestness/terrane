# std/core/utf8

Pure zero-allocation RFC 3629 UTF-8 validation and codepoint counting.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `is_ascii(src: bytes) -> bool`

## `is_valid_utf8(src: bytes) -> bool`

## `count_codepoints(src: bytes) -> int`
- Returns `0 <= result <= len(src)`
