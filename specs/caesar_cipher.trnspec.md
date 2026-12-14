# caesar_cipher

Practical UTF-8 byte-buffer text processor: Caesar letter cipher and word counter,
proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## `shift_ascii(src: bytes, shift: int) -> bytes`
- Given `0 <= shift <= 25`

## `count_words(src: bytes) -> int`
- Returns `>= 0`
