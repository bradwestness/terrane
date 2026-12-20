# ext/brotli/dict

RFC 7932 Appendix A static dictionary (122,784 bytes, SHA-256 `20e42eb1...35c70`) and all 121
Appendix B word transforms for pure-Terrane Brotli decompression.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `dict_size_bits(word_len: int) -> int`

Returns RFC 7932 `size_bits_by_length[word_len]` (`0` if `word_len < 4` or `word_len > 24`).

- Returns `0 <= result <= 11`

| word_len | returns |
| --- | --- |
| 3 | 0 |
| 4 | 10 |
| 6 | 11 |
| 24 | 5 |
| 25 | 0 |

### `dict_word_transform(word_len: int, word_id: int, transform_id: int) -> bytes`

Looks up word `word_id` of length `word_len` (`4..=24`) in the RFC 7932 Appendix A static
dictionary and applies Appendix B transform `transform_id` (`0..=120`), returning `""` on
out-of-range inputs.

| word_len | word_id | transform_id | returns |
| --- | --- | --- | --- |
| 4 | 0 | 0 | "time" |
| 4 | 0 | 1 | "time " |
| 4 | 0 | 2 | " time " |
| 4 | 0 | 4 | "Time " |
| 4 | 0 | 3 | "ime" |
| 3 | 0 | 0 | "" |
| 4 | 0 | 121 | "" |
