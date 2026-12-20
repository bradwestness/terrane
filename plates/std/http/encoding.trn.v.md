# std/http/encoding

Pure-Terrane, Z3-verified RFC 9110 HTTP content-encoding negotiation and framing helpers:
`Accept-Encoding` q-value negotiation (preferring `zstd > br > gzip > deflate`),
`Content-Encoding` token parsing, `Vary: Accept-Encoding` header merging, compressible MIME
classification, and Z3-proved decompression-bomb ceiling calculation.

Decoupled from concrete compression codecs so Wasm and native callers pay zero bytes for
codecs they do not import (in particular, keeping opt-in `std/brotli`'s 122 KB static
dictionary completely dead-code-stripped unless explicitly imported).

## Constants
- `ENC_UNKNOWN = -1`
- `ENC_IDENTITY = 0`
- `ENC_DEFLATE = 1`
- `ENC_GZIP = 2`
- `ENC_BROTLI = 3`
- `ENC_ZSTD = 4`
- `ALLOW_DEFLATE = 1`
- `ALLOW_GZIP = 2`
- `ALLOW_BROTLI = 4`
- `ALLOW_ZSTD = 8`
- `ALLOW_STANDARD = 11`
- `ALLOW_ALL = 15`
- `DEFAULT_MAX_DECOMPRESS = 16777216`
- `DEFAULT_MIN_COMPRESS = 256`
- `DEFAULT_MAX_RATIO = 100`
- `MAX_BOMB_CEILING = 67108864`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Behavior

### `parse_encoding_token(tok: bytes) -> int`

Case-insensitively parses a single HTTP content-coding token (trimming surrounding ASCII
whitespace), returning `ENC_IDENTITY` (`0`), `ENC_DEFLATE` (`1`), `ENC_GZIP` (`2`, accepting
`gzip` and `x-gzip`), `ENC_BROTLI` (`3`), `ENC_ZSTD` (`4`), or `ENC_UNKNOWN` (`-1`).

- Returns `-1 <= result <= 4`

| tok | returns |
| --- | --- |
| "zstd" | 4 |
| "  BR  " | 3 |
| "gzip" | 2 |
| "x-gzip" | 2 |
| "Deflate" | 1 |
| "identity" | 0 |
| "lz4" | -1 |
| "" | -1 |

### `encoding_name(enc: int) -> bytes`

Returns the canonical lowercase HTTP `Content-Encoding` header token for `enc` (`"zstd"`,
`"br"`, `"gzip"`, `"deflate"`, or `"identity"`).

| enc | returns |
| --- | --- |
| 4 | "zstd" |
| 3 | "br" |
| 2 | "gzip" |
| 1 | "deflate" |
| 0 | "identity" |
| -1 | "identity" |

### `parse_qvalue_milli(src: bytes, start: int, end: int) -> int`

Parses an RFC 9110 §12.4.2 quality value (`0`, `0.0`..`0.999`, `1`, `1.000`) within
`src[start..end)` into an integer in `0..=1000`, or `-1` if malformed.

- Given `0 <= start <= end <= len(src)`
- Returns `-1 <= result <= 1000`

| src | start | end | returns |
| --- | --- | --- | --- |
| "1" | 0 | 1 | 1000 |
| "1.000" | 0 | 5 | 1000 |
| "0" | 0 | 1 | 0 |
| "0.5" | 0 | 3 | 500 |
| "0.75" | 0 | 4 | 750 |
| "0.125" | 0 | 5 | 125 |
| "1.001" | 0 | 5 | -1 |
| "0.1234" | 0 | 6 | -1 |
| "abc" | 0 | 3 | -1 |

### `negotiate_encoding(accept_enc: bytes, allow_mask: int) -> int`

Negotiates the best response content-coding from an RFC 9110 `Accept-Encoding` header and
server-enabled `allow_mask` (`ALLOW_DEFLATE | ALLOW_GZIP | ALLOW_BROTLI | ALLOW_ZSTD`).
Honors explicit `q=0` rejections and `*` wildcards, selects the highest q-value, and breaks
ties in strict preference order `zstd > br > gzip > deflate > identity`. Returns `-1` when
no acceptable encoding (not even `identity`) is permitted (HTTP `406 Not Acceptable`).

- Returns `-1 <= result <= 4`

| accept_enc | allow_mask | returns |
| --- | --- | --- |
| "" | 15 | 0 |
| "gzip, deflate, br, zstd" | 15 | 4 |
| "gzip, deflate, br, zstd" | 11 | 4 |
| "gzip, deflate, br" | 15 | 3 |
| "gzip, deflate, br" | 11 | 2 |
| "gzip;q=0.5, deflate;q=0.9" | 15 | 1 |
| "zstd;q=0, br;q=0.8, gzip;q=0.8" | 15 | 3 |
| "zstd;q=0, *;q=0.5" | 15 | 3 |
| "identity;q=0, gzip;q=0" | 2 | -1 |
| "*;q=0" | 15 | -1 |

### `parse_content_encoding(header_val: bytes) -> int`

Parses an HTTP `Content-Encoding` header value into `ENC_IDENTITY` (`0`, including empty
header), `ENC_DEFLATE` (`1`), `ENC_GZIP` (`2`), `ENC_BROTLI` (`3`), `ENC_ZSTD` (`4`), or
`ENC_UNKNOWN` (`-1`, including unsupported or multi-layered encodings).

- Returns `-1 <= result <= 4`

| header_val | returns |
| --- | --- |
| "" | 0 |
| "  " | 0 |
| "gzip" | 2 |
| "ZSTD" | 4 |
| "br" | 3 |
| "gzip, br" | -1 |

### `vary_accept_encoding(existing_vary: bytes) -> bytes`

Merges `"Accept-Encoding"` into an existing `Vary` header value without duplicating it
(preserving `"*"` unchanged).

| existing_vary | returns |
| --- | --- |
| "" | "Accept-Encoding" |
| "*" | "*" |
| "Origin" | "Origin, Accept-Encoding" |
| "Origin, accept-encoding" | "Origin, accept-encoding" |

### `is_compressible_content_type(content_type: bytes) -> bool`

Returns `true` for text and structured payload MIME types (`text/*`, `application/json`,
`application/xml`, `application/javascript`, `application/wasm`, `+json`, `+xml`) and `false`
for already-compressed or unknown binary media.

| content_type | returns |
| --- | --- |
| "text/html; charset=utf-8" | true |
| "application/json" | true |
| "application/problem+json" | true |
| "image/svg+xml" | true |
| "image/png" | false |
| "application/gzip" | false |
| "application/octet-stream" | false |

### `compute_bomb_limit(compressed_len: int, max_bytes: int, max_ratio: int) -> int`

Computes a strict, Z3-proved decompression-bomb ceiling `min(max_bytes, max(4096, compressed_len * max_ratio))`
clamped to `[0, MAX_BOMB_CEILING]`.

- Given `0 <= compressed_len <= 67108864 and 0 <= max_bytes <= 67108864 and 1 <= max_ratio <= 1000`
- Returns `0 <= result <= max_bytes`

| compressed_len | max_bytes | max_ratio | returns |
| --- | --- | --- | --- |
| 10 | 1048576 | 100 | 4096 |
| 100 | 1048576 | 100 | 10000 |
| 500000 | 1048576 | 100 | 1048576 |
| 100 | 2048 | 100 | 2048 |
| 0 | 0 | 100 | 0 |
