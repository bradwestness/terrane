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

### `test_pave_router_reverse_url_and_problem_json() -> bool`

Verifies `ext/pave/router` typed multi-param matching (`:param`, `:id:int`, `*wildcard`), `route_group_path`, `url_for_1`/`url_for_1_i64`/`url_for_2`, `accepts_json`/`negotiate_format`, RFC 9457 `problem_response`/`problem_or_html`, and `405` `method_not_allowed` with `Allow`.

### `test_form_errors_and_multipart_streaming() -> bool`

Verifies `ext/pave/forms` `FormErrors` validators, XSS-safe `errors_render_html`, RFC 9457 `422` `errors_render_problem_json`, and zero-copy streaming `multipart/form-data` text and binary file parts.

### `test_pave_webview_bridge_and_swap() -> bool`

Verifies `ext/pave/webview` runtime script tags, declarative `pave-action` bridge, safe JS-escaped partial DOM swaps (`webview_swap_js`, `webview_swap_outer_js`, `webview_set_text_js`), `webview_theme_js`, and `webview_action_name`/`webview_action_payload`.

### `test_route_table_head_and_405() -> bool`

Verifies `ext/pave/router` declarative `RouteTable` (`routes_new`, `routes_add`, `routes_add_group`,
`routes_resolve`), automatic `HEAD`-on-`GET`, deduplicated `405 Allow` headers, and `404` fallback.

### `test_components_dropdown_and_confirm() -> bool`

Verifies `ext/pave/components` `<pave-dropdown>` and `<pave-confirm>` registration and XSS-escaped
`pave_dropdown_html` / `pave_confirm_html` builders alongside `ext/pave/webview` append/prepend/OOB/toast helpers.
