# cli/http/dispatch

Self-hosted HTTP/1.1 route dispatcher and handler argument binder for `HttpPlateServer`,
composing `cli/http/wire::{http_match_route, http_percent_decode}` and `std/core/parse` to
resolve routes (404 / 405 + `Allow` header) and encode bound handler arguments in canonical
`TypedVal` binary TLV.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/http` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `http_dispatch_route(req_tlv: bytes) -> bytes`

Resolves an incoming HTTP request (`method`, `target`, `headers`, `body`) against the compiled
`## Routes` table in `req_tlv`, matching path patterns, computing 404/405 + `Allow` errors, and
binding `:param` (with percent-decoding and strict `i64` validation) plus `body`/`path`/`query`/`method`/`headers`
arguments into canonical `TypedVal` TLV (`[0x00, u32 handler, u32 argc, TypedVal...]` on match or
`[0x01, u16 status, u32 allow, u32 err_msg]` on error).

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

#### Case "empty request returns 500 error"
- req_tlv: b""
- returns: b"\x01\xf4\x01\x00\x00\x00\x00\x16\x00\x00\x00malformed dispatch TLV"
