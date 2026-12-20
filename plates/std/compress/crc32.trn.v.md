# std/compress/crc32

Pure, zero-allocation table-driven IEEE 802.3 CRC-32 (RFC 1952 / GZIP / PNG / ZIP) and
RFC 1950 Adler-32 (zlib / HTTP `deflate`) checksums.

## Permissions
- Only: `pure`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 8 KB
- Memory: <= 64 KB
- Fuel: <= 100,000
- Overflow: checked

## Behavior

### `crc32_update(running: int, src: bytes, start: int, length: int) -> int`

Updates an IEEE 802.3 CRC-32 checksum over `src[start..start+length]` (pass `running = 0` for
a fresh buffer). Returns `0` if the slice range is out of bounds.

- Returns `0 <= result <= 4294967295`

| running | src | start | length | returns |
| --- | --- | --- | --- | --- |
| 0 | "" | 0 | 0 | 0 |
| 0 | "123456789" | 0 | 9 | 3421780262 |
| 0 | "xx123456789yy" | 2 | 9 | 3421780262 |
| 0 | "terrane" | 0 | 7 | 283450622 |

### `crc32_slice(src: bytes, start: int, length: int) -> int`

Computes the IEEE 802.3 CRC-32 checksum of `src[start..start+length]`.

- Returns `0 <= result <= 4294967295`

| src | start | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "123456789" | 0 | 9 | 3421780262 |
| "terrane" | 0 | 7 | 283450622 |

### `crc32(src: bytes) -> int`

Computes the IEEE 802.3 CRC-32 checksum of `src`.

- Returns `0 <= result <= 4294967295`

| src | returns |
| --- | --- |
| "" | 0 |
| "123456789" | 3421780262 |
| "terrane" | 283450622 |

#### Fuzz (25 runs, `s`: bytes(0..=32))
- `crc32(s) == crc32_slice(s, 0, len(s))`

### `adler32_update(running: int, src: bytes, start: int, length: int) -> int`

Updates an RFC 1950 Adler-32 checksum over `src[start..start+length]` (pass `running = 1` for
a fresh buffer). Returns `1` if the slice range is out of bounds.

- Returns `0 <= result <= 4294967295`

| running | src | start | length | returns |
| --- | --- | --- | --- | --- |
| 1 | "" | 0 | 0 | 1 |
| 1 | "Wikipedia" | 0 | 9 | 300286872 |
| 1 | "xxWikipediayy" | 2 | 9 | 300286872 |
| 1 | "terrane" | 0 | 7 | 200737522 |

### `adler32_slice(src: bytes, start: int, length: int) -> int`

Computes the RFC 1950 Adler-32 checksum of `src[start..start+length]`.

- Returns `0 <= result <= 4294967295`

| src | start | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 1 |
| "Wikipedia" | 0 | 9 | 300286872 |
| "terrane" | 0 | 7 | 200737522 |

### `adler32(src: bytes) -> int`

Computes the RFC 1950 Adler-32 checksum of `src`.

- Returns `0 <= result <= 4294967295`

| src | returns |
| --- | --- |
| "" | 1 |
| "Wikipedia" | 300286872 |
| "terrane" | 200737522 |

#### Fuzz (25 runs, `s`: bytes(0..=32))
- `adler32(s) == adler32_slice(s, 0, len(s))`
