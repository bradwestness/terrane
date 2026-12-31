# ext/pave/router

Zero-allocation typed multi-parameter URL routing (`:param`, `:param:int`, `*wildcard`), route
group joining, verified reverse URL formatting (`url_for_*`), `Accept` content negotiation
(`HTML` vs `JSON`), `405 Method Not Allowed` with `Allow` headers, and RFC 9457
`application/problem+json` error envelopes for Pave web applications.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Constants
- `FMT_HTML = 1`
- `FMT_JSON = 2`
- `MAX_PARAMS = 8`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` typed route matcher (`:param`, `:id:int`, `*wildcard`), reverse URL builder (`url_for_*`), `Accept` negotiator, RFC 9457 `problem_response`/`problem_or_html`, and `method_not_allowed` (`405 Allow`). Never hand-roll integer path parsing or error JSON.

## Behavior

### `route_match_slice(pattern: bytes, raw: bytes, path_off: int, path_len: int, out_spans: buf) -> bool`

Zero-allocation typed multi-parameter route matcher comparing `pattern` against the slice
`raw[path_off..path_off + path_len)`. Supports literal segments, non-empty `:name` parameters,
strict decimal integer `:name:int` parameters, and trailing `*name` wildcards (capturing remaining
slash-separated path segments). Writes `[val_off, val_len]` pairs sequentially into
`out_spans[0..16)` (up to 8 parameters) and returns `true` iff every segment and type constraint
matches.

- Given `0 <= path_off and 0 <= path_len and path_off <= len(raw) and path_len <= len(raw) - path_off and len(out_spans) >= 16`

| pattern | raw | path_off | path_len | out_spans | returns |
| --- | --- | --- | --- | --- | --- |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/42" | 0 | 19 | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | true |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/abc" | 0 | 20 | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | false |
| "/files/*path" | "/files/css/app.css" | 0 | 18 | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | true |
| "/files/*path" | "/files/" | 0 | 7 | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | false |
| "/" | "/" | 0 | 1 | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | true |

### `route_match(pattern: bytes, target: bytes, out_spans: buf) -> bool`

Matches `pattern` against HTTP request `target` (automatically stripping any `?query` suffix),
writing captured `[val_off, val_len]` pairs into `out_spans[0..16)`.

- Given `len(out_spans) >= 16`

| pattern | target | out_spans | returns |
| --- | --- | --- | --- |
| "/notes/:id:int/pin" | "/notes/7/pin?from=list" | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | true |
| "/notes/:id:int/pin" | "/notes/7/delete" | [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | false |

### `route_param_slice(pattern: bytes, raw: bytes, path_off: int, path_len: int, name: bytes, out_span: buf) -> bool`

Zero-allocation named parameter lookup matching `pattern` against `raw[path_off..path_off + path_len)`
(enforcing all literal and `:int` constraints) and writing `[val_off, val_len]` for `:name`,
`:name:int`, or `*name` into `out_span[0..2)`.

- Given `0 <= path_off and 0 <= path_len and path_off <= len(raw) and path_len <= len(raw) - path_off and len(out_span) >= 2`

| pattern | raw | path_off | path_len | name | out_span | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/42" | 0 | 19 | "org" | [0, 0] | true |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/42" | 0 | 19 | "missing" | [0, 0] | false |

### `route_param_i64(pattern: bytes, raw: bytes, path_off: int, path_len: int, name: bytes, fallback: int) -> int`

Zero-allocation typed integer parameter extractor matching `pattern` against
`raw[path_off..path_off + path_len)` and parsing parameter `name` as a strict signed 64-bit
integer, returning `fallback` if the route does not match or the segment is not a valid integer.

- Given `0 <= path_off and 0 <= path_len and path_off <= len(raw) and path_len <= len(raw) - path_off`

| pattern | raw | path_off | path_len | name | fallback | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "/notes/:id:int/pin" | "/notes/42/pin" | 0 | 13 | "id" | -1 | 42 |
| "/notes/:id:int/pin" | "/notes/abc/pin" | 0 | 14 | "id" | -1 | -1 |
| "/api/notes/:id:int" | "/api/notes/99" | 0 | 13 | "id" | -1 | 99 |

### `route_param_str(pattern: bytes, target: bytes, name: bytes) -> bytes`

Zero-copy parameter extractor matching `pattern` against `target` (ignoring `?query`) and
returning a `bytes` subslice for `:name`, `:name:int`, or `*name` (or `""` if unmatched).

| pattern | target | name | returns |
| --- | --- | --- | --- |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/42?x=1" | "org" | "acme" |
| "/files/*path" | "/files/a/b/c.js?v=2" | "path" | "a/b/c.js" |
| "/orgs/:org/notes/:id:int" | "/orgs/acme/notes/bad" | "org" | "" |

### `route_group_path(prefix: bytes, sub_pattern: bytes) -> bytes`

Normalizes and joins a route group `prefix` with `sub_pattern` (handling leading/trailing slashes).

| prefix | sub_pattern | returns |
| --- | --- | --- |
| "/api/v1" | "/notes/:id:int" | "/api/v1/notes/:id:int" |
| "/api/" | "/" | "/api" |
| "" | "/notes" | "/notes" |

### `url_for_1(pattern: bytes, v0: bytes) -> bytes`

Reverse-routes `pattern` by substituting the first `:param` / `:param:int` (RFC 3986
percent-encoded) or `*wildcard` placeholder with `v0`.

| pattern | v0 | returns |
| --- | --- | --- |
| "/notes/:id:int/pin" | "42" | "/notes/42/pin" |
| "/users/:name" | "a b" | "/users/a%20b" |
| "/files/*path" | "css/app.css" | "/files/css/app.css" |

### `url_for_1_i64(pattern: bytes, v0: int) -> bytes`

Reverse-routes `pattern` by substituting the first placeholder with decimal integer `v0`.

| pattern | v0 | returns |
| --- | --- | --- |
| "/notes/:id:int/pin" | 42 | "/notes/42/pin" |
| "/api/notes/:id:int" | 7 | "/api/notes/7" |

### `url_for_2(pattern: bytes, v0: bytes, v1: bytes) -> bytes`

Reverse-routes `pattern` by substituting the first two placeholders with `v0` and `v1`.

| pattern | v0 | v1 | returns |
| --- | --- | --- | --- |
| "/orgs/:org/notes/:id:int" | "acme" | "42" | "/orgs/acme/notes/42" |

### `accepts_json(accept_hdr: bytes) -> bool`

Returns `true` when an HTTP `Accept` header explicitly prefers `application/json` or
`application/problem+json` over `text/html`.

| accept_hdr | returns |
| --- | --- |
| "application/json" | true |
| "application/problem+json, */*;q=0.8" | true |
| "text/html,application/xhtml+xml,*/*;q=0.8" | false |
| "text/html, application/json" | false |
| "" | false |

### `negotiate_format(accept_hdr: bytes) -> int`

Returns `FMT_JSON` (`2`) when `accepts_json(accept_hdr)` holds, or `FMT_HTML` (`1`) otherwise.

- Returns `result == 1 or result == 2`

| accept_hdr | returns |
| --- | --- |
| "application/json" | 2 |
| "text/html" | 1 |

### `problem_json(status: int, title: bytes, detail: bytes) -> bytes`

Formats a canonical RFC 9457 JSON object `{"type":"about:blank","title":"...","status":N,"detail":"..."}`.

- Returns `len(result) >= 2`

| status | title | detail | returns |
| --- | --- | --- | --- |
| 404 | "Not Found" | "note missing" | "{\"type\":\"about:blank\",\"title\":\"Not Found\",\"status\":404,\"detail\":\"note missing\"}" |

### `problem_response(status: int, title: bytes, detail: bytes) -> bytes`

Encodes an RFC 9457 `application/problem+json; charset=utf-8` `std/http/server` response envelope.

- Returns `len(result) >= 8`

### `problem_or_html(accept_hdr: bytes, status: int, title: bytes, detail: bytes) -> bytes`

Returns an RFC 9457 `application/problem+json` envelope when `accepts_json(accept_hdr)` holds, or
an HTML-escaped error page envelope otherwise.

- Returns `len(result) >= 8`

### `method_not_allowed(accept_hdr: bytes, allowed_methods: bytes) -> bytes`

Encodes a `405 Method Not Allowed` response carrying `Allow: <allowed_methods>` in RFC 9457 JSON
or HTML according to `accept_hdr`.

- Returns `len(result) >= 8`

### `routes_new() -> RouteTable`

Allocates an empty declarative `RouteTable` (up to 64 registered routes) with automatic `HEAD`-on-`GET`
and `405 Allow` resolution.

- Unchecked: `allocates fixed-capacity RouteTable`

### `routes_add(rt: RouteTable, method: bytes, pattern: bytes, route_id: int) -> unit`

Registers `(method, pattern) -> route_id` (`route_id >= 1`) in `rt` (no-op if capacity 64 is full).

- Unchecked: `appends route entry into RouteTable`

### `routes_add_group(rt: RouteTable, prefix: bytes, method: bytes, sub_pattern: bytes, route_id: int) -> unit`

Normalizes and joins `prefix` + `sub_pattern` via `route_group_path` and registers it in `rt`.

- Unchecked: `joins group prefix and registers route entry in RouteTable`

### `routes_resolve(rt: RouteTable, method: bytes, target: bytes) -> RouteMatch`

Resolves `(method, target)` against `rt`: returns `found == true` and `route_id` on exact method
match (or `HEAD` matching a `GET` route); returns `found == false, method_allowed == false` with
deduplicated comma-separated `allowed_methods` (for `405 Method Not Allowed`) when the path matched
other methods; or `found == false, method_allowed == true` for `404 Not Found`.

- Unchecked: `matches target against RouteTable entries and builds Allow header`

### `routes_describe(rt: RouteTable) -> bytes`

Formats every registered route in `rt` as newline-delimited `"METHOD /pattern\n"` lines for
`ext/pave/dev::dev_error_page_html` and local diagnostics.

- Unchecked: `iterates RouteTable entries into formatted summary lines`
