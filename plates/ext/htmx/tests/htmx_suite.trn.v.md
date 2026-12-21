# ext/htmx/tests/htmx_suite

Native test suite verifying diamond-dependency composition of `std/html`, `std/http`, and `ext/htmx`:
passes the same `HtmlBuilder` freely across `std/html/builder` and `ext/htmx/attrs`, proves balanced
nesting across interleaved calls, verifies XSS neutralization in `hx-post` / `HX-Redirect`, and
verifies HTMX request/response header composition over `std/http/server`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/htmx` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_diamond_html_and_htmx_composition() -> bool`

Interleaves `std/html/builder` and `ext/htmx/attrs` on the same `HtmlBuilder` instance (including a form, OOB swap badge, and neutralized `javascript:` `hx-post`) and asserts exact HTML output.

### `test_htmx_http_headers_and_redirect() -> bool`

Verifies `is_hx_request`, `hx_with_trigger`, `hx_with_reswap`, `hx_with_push_url`, and safe/unsafe `hx_redirect` over `std/http/server` envelopes.
