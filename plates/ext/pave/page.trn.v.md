# ext/pave/page

Pave MVC / hypermedia controller helpers: HTML, partial, XML, and RSS responses, automatic
full-page vs partial-fragment rendering (`page_or_partial`), safe redirects (`redirect_see_other`,
`redirect_smart`), and query/form/path extraction helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 250,000
- Overflow: checked

## Behavior

### `route_path(target: bytes) -> bytes`

Returns the path portion of an HTTP request `target` (stripping any `?query` suffix).

| target | returns |
| --- | --- |
| "/forecast?lat=44.98&unit=f" | "/forecast" |
| "/ui/todos?filter=open" | "/ui/todos" |
| "/" | "/" |

### `query_or(target: bytes, key: bytes, fallback: bytes) -> bytes`

Extracts and URL-decodes query parameter `key` from `target`, returning `fallback` when absent or empty.

| target | key | fallback | returns |
| --- | --- | --- | --- |
| "/search?q=Tokyo&unit=c" | "unit" | "f" | "c" |
| "/search?q=Tokyo" | "unit" | "f" | "f" |
| "/search?q=New+York" | "q" | "" | "New York" |

### `form_or(body: bytes, key: bytes, fallback: bytes) -> bytes`

Extracts and URL-decodes field `key` from an `application/x-www-form-urlencoded` request `body`,
returning `fallback` when absent or empty.

| body | key | fallback | returns |
| --- | --- | --- | --- |
| "title=Buy+milk&unit=c" | "title" | "" | "Buy milk" |
| "title=Buy+milk" | "unit" | "f" | "f" |
| "" | "title" | "Untitled" | "Untitled" |

### `html_ok(body: bytes) -> bytes`

Encodes a `200 OK` `text/html; charset=utf-8` response envelope.

- Returns `len(result) >= 8`

### `partial_ok(body: bytes) -> bytes`

Encodes a `200 OK` `text/html; charset=utf-8` HTML fragment response carrying `Vary: Pave-Request`
so caches distinguish partial fragments from full-page loads.

- Returns `len(result) >= 8`

### `xml_ok(body: bytes) -> bytes`

Encodes a `200 OK` `application/xml; charset=utf-8` response envelope.

- Returns `len(result) >= 8`

### `rss_ok(body: bytes) -> bytes`

Encodes a `200 OK` `application/rss+xml; charset=utf-8` response envelope.

- Returns `len(result) >= 8`

### `page_or_partial(req_headers: bytes, full_html: bytes, partial_html: bytes) -> bytes`

Returns `partial_ok(partial_html)` when `req_headers` indicates a non-boosted Pave HATEOAS partial
request (`Pave-Request: true` and not `Pave-Boosted: true`), or `html_ok(full_html)` with
`Vary: Pave-Request` otherwise.

- Returns `len(result) >= 8`

### `redirect_see_other(url: bytes) -> bytes`

Encodes a `303 See Other` response carrying `Location: <url>` when `html_safe_href(url)` holds
(neutralizing unsafe schemes to `/`), suitable for standard POST-Redirect-GET flows.

- Returns `len(result) >= 8`

### `redirect_smart(req_headers: bytes, url: bytes) -> bytes`

Returns a `Pave-Redirect` (`200 OK`) response when `req_headers` indicates a Pave HATEOAS request,
or a standard `303 See Other` `Location` redirect for full-page browser form submissions
(neutralizing unsafe URLs to `/`).

- Returns `len(result) >= 8`

### `default_pave_icon_svg() -> bytes`

Returns the built-in default Terrane tectonic Pave tile SVG app icon / web favicon (interlocking
emerald, cyan, and indigo plates split by Terrane's tilted amber-gold `T` fault seam), used
automatically by `ext/pave/app::handle_dev_and_favicon` and Pave Desktop bundles when no custom
icon is supplied.

- Returns `len(result) >= 64`

### `default_pave_favicon_tag() -> bytes`

Returns the canonical `<link rel="icon" type="image/svg+xml" href="/favicon.svg">` HTML head tag
pointing to the built-in Pave SVG favicon route.

- Returns `len(result) >= 16`
