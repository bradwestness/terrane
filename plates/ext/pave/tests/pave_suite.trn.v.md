# ext/pave/tests/pave_suite

Native test suite verifying Pave (`ext/pave/{page,hyper,attrs,dev}`):
- Diamond-dependency composition of `std/html`, `std/http`, and `ext/pave/attrs` on a single `HtmlBuilder`
- Pave HATEOAS request/response headers (`is_pave_request`, `pave_with_trigger`, `pave_with_reswap`, `pave_with_push_url`, `pave_redirect`) and embedded verified Wasm client (`pave_client_script_tag`)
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

Interleaves `std/html/builder` and `ext/pave/attrs` on the same `HtmlBuilder` instance (including a form, OOB swap badge, and neutralized `javascript:` `pave-get`) and asserts exact HTML output.

### `test_pave_hyper_headers_and_client() -> bool`

Verifies `is_pave_request`, `pave_with_trigger`, `pave_with_reswap`, `pave_with_push_url`, safe/unsafe `pave_redirect`, and `pave_client_script_tag` over `std/http/server` envelopes.

### `test_pave_page_partial_redirects_and_dev() -> bool`

Verifies `page_or_partial`, `redirect_see_other`, `redirect_smart`, `rss_ok`, `xml_ok`, `route_path`, `query_or`, `form_or`, and `ext/pave/dev` live-reload helpers.
