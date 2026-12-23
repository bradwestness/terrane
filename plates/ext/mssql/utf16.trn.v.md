# ext/mssql/utf16

Pure-Terrane, Z3-verified UTF-8 <-> UTF-16LE transcoder (with full BMP & supplementary surrogate
pair support and fail-closed `U+FFFD` replacement for invalid sequences) and MS-TDS 2.2.6.4
`LOGIN7` password obfuscation (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `utf8_to_utf16le(src: bytes) -> bytes`
Encodes UTF-8 `src` into little-endian UTF-16 bytes (`2` bytes per BMP scalar, `4` bytes per
surrogate pair). Replaces malformed UTF-8 bytes with `U+FFFD` (`\xfd\xff`).
- Returns `len(result) % 2 == 0`

| src | returns |
| --- | --- |
| "" | "" |
| "SQL" | "S\x00Q\x00L\x00" |
| "\xc3\xa9" | "\xe9\x00" |
| "\xe2\x82\xac" | "\xac\x20" |
| "\xf0\x9f\x9a\x80" | "\x3d\xd8\x80\xde" |

### `utf16le_to_utf8(src: bytes) -> bytes`
Decodes little-endian UTF-16 bytes `src` into UTF-8 (handling surrogate pairs and replacing
unpaired surrogates with `U+FFFD` `"\xef\xbf\xbd"`). Ignores a trailing odd byte if present.

| src | returns |
| --- | --- |
| "" | "" |
| "S\x00Q\x00L\x00" | "SQL" |
| "\xe9\x00" | "\xc3\xa9" |
| "\xac\x20" | "\xe2\x82\xac" |
| "\x3d\xd8\x80\xde" | "\xf0\x9f\x9a\x80" |
| "\x3d\xd8" | "\xef\xbf\xbd" |

### `utf16le_char_len(u16: bytes) -> int`
Returns the number of 16-bit UTF-16 code units in `u16` (`len(u16) / 2`), as used by MS-TDS
`B_VARCHAR` and `US_VARCHAR` length prefixes.
- Returns `result >= 0`

| u16 | returns |
| --- | --- |
| "" | 0 |
| "S\x00Q\x00L\x00" | 3 |
| "\x3d\xd8\x80\xde" | 2 |

### `tds_password_obfuscate(password_utf8: bytes) -> bytes`
Encodes `password_utf8` as UTF-16LE and applies MS-TDS 2.2.6.4 `LOGIN7` password obfuscation
(swap 4-bit nibbles, then XOR each byte with `0xA5`).
- Returns `len(result) % 2 == 0`

| password_utf8 | returns |
| --- | --- |
| "" | "" |
| "a" | "\xb3\xa5" |
| "SQL" | "\x90\xa5\xb0\xa5\x61\xa5" |
