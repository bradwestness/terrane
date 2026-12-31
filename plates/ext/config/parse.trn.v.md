# ext/config/parse

Pure, Z3-verified human-friendly configuration value parsers (`parse_duration_ms`,
`parse_byte_size`, `is_valid_http_url`) and startup redacted source-dump formatter
(`config_dump_row`, `config_dump_redacted`, `Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `parse_duration_ms` (`"250ms"`, `"30s"`, `"5m"`, `"2h"`, `"1d"`), `parse_byte_size` (`"4KiB"`, `"16MB"`, `"1GiB"`), and `is_valid_http_url` directly in pure code or via `ext/config/loader::{config_get_duration_ms, config_get_byte_size, config_get_http_url}`.
- Print startup settings safely with `config_dump_row(..., is_secret)` + `config_dump_redacted` so secrets always render as `[REDACTED]`.

## Behavior

### `parse_duration_ms(s: bytes) -> int`

Parses a human-friendly non-negative duration string (`ms`, `s`, `m`, `h`, `d`, case-insensitive,
trimmed; bare integers default to milliseconds) into milliseconds (`0..=315360000000`, up to 10
years), returning `-1` on invalid syntax or overflow.

- Returns `result >= -1`

| s | returns |
| --- | --- |
| "250ms" | 250 |
| "30s" | 30000 |
| "5m" | 300000 |
| "2h" | 7200000 |
| "1d" | 86400000 |
| "  10S  " | 10000 |
| "" | -1 |
| "-5s" | -1 |
| "10w" | -1 |

### `parse_byte_size(s: bytes) -> int`

Parses a human-friendly non-negative byte size (`B`, `KB`, `KiB`, `MB`, `MiB`, `GB`, `GiB`,
case-insensitive, trimmed; bare integers default to bytes) into bytes (`0..=1099511627776`, up to
1 TiB), returning `-1` on invalid syntax or overflow.

- Returns `result >= -1`

| s | returns |
| --- | --- |
| "512" | 512 |
| "512B" | 512 |
| "4KiB" | 4096 |
| "4KB" | 4000 |
| "16MB" | 16000000 |
| "16MiB" | 16777216 |
| "2GB" | 2000000000 |
| "1GiB" | 1073741824 |
| "" | -1 |
| "12XB" | -1 |

### `is_valid_http_url(s: bytes) -> bool`

Returns `true` iff trimmed `s` begins with `http://` or `https://`, contains a non-empty host
segment (without spaces, control characters, or empty host before `/`/`:`/`?`/`#`), and has total
length `<= 4096`.

| s | returns |
| --- | --- |
| "https://api.example.com/v1" | true |
| "http://127.0.0.1:8080/health" | true |
| "ftp://files.example.com" | false |
| "https://" | false |
| "https://bad host/a" | false |
| "" | false |

### `config_dump_row(key: bytes, source: bytes, value: bytes, is_secret: bool) -> bytes`

Formats one sanitized TSV row `<key>\t<source>\t<value_or_REDACTED>\n` (replacing `value` with
`"[REDACTED]"` whenever `is_secret == true` and stripping embedded tabs/CR/LF).

- Returns `len(result) >= 3`

| key | source | value | is_secret | returns |
| --- | --- | --- | --- | --- |
| "db.url" | "env" | "postgres://..." | true | "db.url\tenv\t[REDACTED]\n" |
| "port" | "flag" | "8080" | false | "port\tflag\t8080\n" |

### `config_dump_redacted(rows_tsv: bytes) -> bytes`

Renders a startup configuration provenance table (`KEY | SOURCE | VALUE`) from newline-delimited
`config_dump_row` TSV lines, suitable for logging at boot without leaking secrets.

- Returns `len(result) >= 20`
