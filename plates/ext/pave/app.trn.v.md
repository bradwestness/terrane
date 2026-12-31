# ext/pave/app

Zero-allocation Pave web framework bridge over `ext/http/app::{Request, Response}`. Composes
`ext/pave/router`, `ext/pave/page`, `ext/pave/hyper`, and `ext/pave/dev` directly onto
`ext/http/app`'s multi-core `SO_REUSEPORT` + `epoll`/`kqueue`/`io_uring` runtime and reusable
per-worker `StrBuf` (`app::res_sb`) buffers.

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Primary controller bridge over `ext/http/app`: use `res_html_sb` / `res_partial_sb` with `ext/http/app::res_sb(res)` for zero-copy SSR, `res_page_or_partial` for HATEOAS, `res_html_422` for validation errors, `res_redirect` for smart `Pave-Redirect`/`303`, and `handle_dev_and_favicon` for `/__dev/boot` + `/favicon.ico`.

## Behavior

### `req_is_pave(req: ext/http/app::Request) -> bool`

Zero-allocation check returning `true` iff `req` carries `Pave-Request: true`.

- Unchecked: `inspects Pave-Request header slice on ext/http/app::Request`

### `req_is_pave_boosted(req: ext/http/app::Request) -> bool`

Zero-allocation check returning `true` iff `req` carries `Pave-Boosted: true`.

- Unchecked: `inspects Pave-Boosted header slice on ext/http/app::Request`

### `req_wants_partial(req: ext/http/app::Request) -> bool`

Returns `true` iff `req` is a non-boosted Pave HATEOAS partial request (`Pave-Request: true` and
not `Pave-Boosted: true`).

- Unchecked: `combines req_is_pave and req_is_pave_boosted`

### `req_is_history_restore(req: ext/http/app::Request) -> bool`

Zero-allocation check returning `true` iff `req` carries `Pave-History-Restore-Request: true`.

- Unchecked: `inspects Pave-History-Restore-Request header slice on ext/http/app::Request`

### `req_pave_target(req: ext/http/app::Request) -> bytes`

Returns the `Pave-Target` header value on `req`, or empty bytes if absent.

- Unchecked: `inspects Pave-Target header slice on ext/http/app::Request`

### `req_pave_trigger(req: ext/http/app::Request) -> bytes`

Returns the `Pave-Trigger` header value on `req`, or empty bytes if absent.

- Unchecked: `inspects Pave-Trigger header slice on ext/http/app::Request`

### `req_accepts_json(req: ext/http/app::Request) -> bool`

Zero-allocation `Accept` negotiation on `req`, returning `true` when the client explicitly prefers
`application/json` or `application/problem+json` over `text/html`.

- Unchecked: `delegates Accept header slice to ext/pave/router::accepts_json`

### `req_route_match(req: ext/http/app::Request, pattern: bytes, out_spans: buf) -> bool`

Zero-allocation typed multi-parameter route matcher directly over `req`'s path slice.

- Given `len(out_spans) >= 16`
- Unchecked: `delegates Request path slice to ext/pave/router::route_match_slice`

### `req_param_i64(req: ext/http/app::Request, pattern: bytes, name: bytes, fallback: int) -> int`

Zero-allocation typed `:name:int` parameter extractor directly over `req`'s path slice.

- Unchecked: `delegates Request path slice to ext/pave/router::route_param_i64`

### `req_param_str(req: ext/http/app::Request, pattern: bytes, name: bytes) -> bytes`

Zero-copy parameter extractor returning a `bytes` subslice for `:name`, `:name:int`, or `*name`
from `req`'s path slice (or `""` if unmatched).

- Unchecked: `delegates Request path slice to ext/pave/router::route_param_slice`

### `req_query_decoded(req: ext/http/app::Request, key: bytes, fallback: bytes) -> bytes`

Extracts and URL-decodes query parameter `key` from `req` (returning `fallback` if absent or empty).

- Unchecked: `extracts and URL-decodes query parameter slice from Request`

### `req_query_int_clamped(req: ext/http/app::Request, key: bytes, fallback: int, min_v: int, max_v: int) -> int`

Parses integer query parameter `key` from `req` clamped to `[min_v, max_v]` (falling back to
clamped `fallback` when absent or invalid).

- Given `min_v <= max_v`
- Returns `result >= min_v and result <= max_v`

### `req_query_bool(req: ext/http/app::Request, key: bytes, fallback: bool) -> bool`

Parses boolean query parameter `key` from `req` (`1`/`true`/`yes`/`on` vs `0`/`false`/`no`/`off`),
returning `fallback` when absent or unrecognized.

- Unchecked: `delegates Request target slice to ext/pave/page::query_bool`

### `req_query_one_of(req: ext/http/app::Request, key: bytes, allowed_csv: bytes, fallback: bytes) -> bytes`

Extracts query parameter `key` from `req` if present in `allowed_csv`, else returns `fallback`.

- Unchecked: `delegates Request target slice to ext/pave/page::query_one_of`

### `req_param_int_clamped(req: ext/http/app::Request, pattern: bytes, name: bytes, fallback: int, min_v: int, max_v: int) -> int`

Extracts typed `:name:int` path parameter from `req` clamped to `[min_v, max_v]`.

- Given `min_v <= max_v`
- Returns `result >= min_v and result <= max_v`

### `req_paginate(req: ext/http/app::Request, total_items: int, default_per_page: int, max_per_page: int) -> ext/pave/page::PageSlice`

Reads `?page=` and `?per_page=` from `req` and computes a clamped SQL-safe `PageSlice`.

- Given `max_per_page >= 1 and max_per_page <= 1000`
- Unchecked: `reads Request pagination query parameters and delegates to ext/pave/page::pave_paginate`

### `req_form_or(req: ext/http/app::Request, key: bytes, fallback: bytes) -> bytes`

Extracts and URL-decodes `application/x-www-form-urlencoded` form field `key` from `req`'s body
(returning `fallback` if absent or empty).

- Unchecked: `extracts form field from Request decoded body`

### `res_html_sb(res: ext/http/app::Response, b: std/alloc/str_buf::StrBuf) -> unit`

Zero-copy SSR writer emitting HTML accumulated in `b` (typically `app::res_sb(res)` populated via
a Pave `render_<view>_into` template) as `200 OK` `text/html; charset=utf-8`.

- Unchecked: `emits StrBuf slice via ext/http/app::res_html_slice`

### `res_partial_sb(res: ext/http/app::Response, b: std/alloc/str_buf::StrBuf) -> unit`

Emits a Pave HTML partial accumulated in `b` with `200 OK` and `Vary: Pave-Request`.

- Unchecked: `emits StrBuf slice with Vary: Pave-Request header`

### `res_page_or_partial(res: ext/http/app::Response, req: ext/http/app::Request, full_html: bytes, partial_html: bytes) -> unit`

Emits `partial_html` with `Vary: Pave-Request` when `req_wants_partial(req)` holds, or `full_html`
with `Vary: Pave-Request` otherwise.

- Unchecked: `selects full vs partial HTML response on ext/http/app::Response`

### `res_redirect(res: ext/http/app::Response, req: ext/http/app::Request, url: bytes) -> unit`

Emits a `Pave-Redirect` (`200 OK`) response for Pave requests or a `303 See Other` `Location`
redirect for browser submissions (neutralizing unsafe schemes to `/`).

- Unchecked: `emits smart Pave-Redirect or 303 See Other on ext/http/app::Response`

### `res_html_422(res: ext/http/app::Response, html: bytes) -> unit`

Emits a `422 Unprocessable Entity` `text/html; charset=utf-8` validation fragment carrying
`Vary: Pave-Request` so `ext/pave/client` swaps inline field errors in place.

- Unchecked: `emits 422 HTML validation envelope via ext/http/app::res_send_envelope`

### `res_pave_headers(res: ext/http/app::Response, status: int, html: bytes, retarget: bytes, reswap: bytes, trigger: bytes, push_url: bytes) -> unit`

Emits an HTML response with status `status` (`200`, `422`, etc.) and any non-empty Pave response
headers (`Pave-Retarget`, `Pave-Reswap`, `Pave-Trigger`, `Pave-Push-Url`) plus `Vary: Pave-Request`.

- Unchecked: `attaches Pave response headers and emits via ext/http/app::res_send_envelope`

### `res_problem(res: ext/http/app::Response, status: int, title: bytes, detail: bytes) -> unit`

Emits an RFC 9457 `application/problem+json; charset=utf-8` error response directly onto `res`.

- Unchecked: `emits RFC 9457 Problem Details envelope via ext/http/app::res_send_envelope`

### `res_negotiate_error(res: ext/http/app::Response, req: ext/http/app::Request, status: int, title: bytes, detail: bytes) -> unit`

Emits RFC 9457 `application/problem+json` when `req_accepts_json(req)` holds, or a clean
HTML-escaped error page otherwise.

- Unchecked: `negotiates RFC 9457 JSON vs HTML error response on ext/http/app::Response`

### `req_query_raw(req: ext/http/app::Request) -> bytes`

Returns the zero-copy raw query string slice after `'?'` from `req`'s target (or empty bytes if
no query string is present), ready to pass directly to synthesized `## Models` `bind_<Model>_query`.

- Unchecked: `slices raw query string after '?' on ext/http/app::Request`

### `res_bind_error_or_html(res: ext/http/app::Response, req: ext/http/app::Request, errs: ext/pave/forms::FormErrors, html: bytes) -> unit`

Emits a `422 Unprocessable Entity` RFC 9457 `application/problem+json` field-errors payload when
`req_accepts_json(req)` holds, or `422` HTML (`html`, typically a sticky re-rendered form partial)
with `Vary: Pave-Request` otherwise.

- Unchecked: `negotiates 422 Problem JSON vs sticky HTML form response on ext/http/app::Response`

### `res_method_not_allowed(res: ext/http/app::Response, req: ext/http/app::Request, allowed_methods: bytes) -> unit`

Emits `405 Method Not Allowed` carrying `Allow: <allowed_methods>` in RFC 9457 JSON or HTML
according to `req`'s `Accept` header.

- Unchecked: `emits 405 Allow response via ext/http/app::res_send_envelope`

### `handle_dev_and_favicon(res: ext/http/app::Response, req: ext/http/app::Request, boot_token: bytes) -> bool`

Handles `GET /__dev/boot` (when `boot_token` is non-empty) and `GET /favicon.svg` / `GET /favicon.ico`
(serving the built-in default Pave SVG icon with `200 OK`, `image/svg+xml; charset=utf-8`, and
`Cache-Control: public, max-age=86400`) on `res`, returning `true` if the request was handled.

- Unchecked: `handles built-in dev-reload boot and default Pave SVG favicon routes on ext/http/app::Response`
