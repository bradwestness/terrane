# std/text/url

Pure, Z3-verified RFC 3986 structured URL parser & formatter (`url_parse`, `url_format`, including
IPv6 bracket hosts, userinfo, ports, queries, and fragments) plus `application/x-www-form-urlencoded`
query/form codecs (`form_encode_component`, `form_decode_component`, `query_get`, `query_has`,
`QueryBuilder`) built over `std/text/str`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

## Guidance
- Pure RFC 3986 URL parser; for building query strings directly into a `StrBuf` without intermediate allocations, pair with `std/http/wire::{url_encode_into, url_push_query_param}`.

## Behavior

### `url_parse(raw: bytes) -> ParsedUrl`

Parses an absolute URL `scheme://[userinfo@]host[:port][/path][?query][#fragment]` (including
IPv6 literal hosts like `[::1]:8080`). Returns `ok = false` if missing a valid scheme or host.

### `url_format(u: ParsedUrl) -> bytes`

Re-serializes a `ParsedUrl` back into canonical RFC 3986 URL text.

### `form_encode_component(s: bytes) -> bytes`

Encodes `s` for `application/x-www-form-urlencoded` (spaces become `+`, unreserved RFC 3986 bytes
stay literal, all other bytes become `%XX`).

| s | returns |
| --- | --- |
| "hello world" | "hello+world" |
| "a&b=c" | "a%26b%3Dc" |

### `form_decode_component(s: bytes) -> bytes`

Decodes `application/x-www-form-urlencoded` (`+` -> space, `%XX` -> byte).

| s | returns |
| --- | --- |
| "hello+world%21" | "hello world!" |
| "a%26b%3Dc" | "a&b=c" |

### `query_has(query: bytes, key: bytes) -> bool`

Returns `true` iff `query` (with or without leading `?`) contains parameter `key`.

### `query_get(query: bytes, key: bytes) -> bytes`

Returns the form-decoded value of the first parameter matching `key` in `query`, or empty bytes.

| query | key | returns |
| --- | --- | --- |
| "q=hello+world&page=2" | "q" | "hello world" |
| "?q=hello+world&page=2" | "page" | "2" |
| "a=1&b=2" | "missing" | "" |

### `query_builder_new() -> QueryBuilder`

Creates an empty `application/x-www-form-urlencoded` query/form builder.

### `query_builder_add(qb: QueryBuilder, key: bytes, val: bytes) -> unit`

Appends `form_encode_component(key)=form_encode_component(val)` separated by `&`.

### `query_builder_finish(qb: QueryBuilder) -> bytes`

Returns the finished query/form string.
