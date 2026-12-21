# ext/pave/tests/pave_suite

Native test suite verifying Pave (`ext/pave/{page,hx,attrs,dev}`):
- Diamond-dependency composition of `std/html`, `std/http`, and `ext/pave/attrs` on a single `HtmlBuilder`
- HTMX request/response headers (`is_hx_request`, `hx_with_trigger`, `hx_with_reswap`, `hx_with_push_url`, `hx_redirect`)
- MVC page/partial negotiation (`page_or_partial`), safe redirects (`redirect_see_other`, `redirect_smart`), XML/RSS envelopes, and query/form extraction
- `terrane dev` live-reload helpers (`is_dev_boot_request`, `dev_boot_response`, `dev_reload_script`)

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_diamond_html_and_pave_attrs() -> bool`

Interleaves `std/html/builder` and `ext/pave/attrs` on the same `HtmlBuilder` instance (including a form, OOB swap badge, and neutralized `javascript:` `hx-post`) and asserts exact HTML output.

### `test_pave_hx_headers_and_redirect() -> bool`

Verifies `is_hx_request`, `hx_with_trigger`, `hx_with_reswap`, `hx_with_push_url`, and safe/unsafe `hx_redirect` over `std/http/server` envelopes.

### `test_pave_page_partial_redirects_and_dev() -> bool`

Verifies `page_or_partial`, `redirect_see_other`, `redirect_smart`, `rss_ok`, `xml_ok`, `route_path`, `query_or`, `form_or`, and `ext/pave/dev` live-reload helpers.
