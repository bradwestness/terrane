# ext/pave/tests/batteries_suite

Native test suite verifying Pave Phase 3 core web-app batteries (`ext/pave/{forms,flash,guard}`):
- `FormErrors` validation (`validate_required`, `validate_len`, `validate_email`, `validate_int_range`), XSS-escaped HTML rendering, and RFC 9457 `422` JSON field errors
- Streaming zero-copy RFC 7578 `multipart/form-data` parsing (`form_multipart_boundary`, `multipart_next`, `multipart_field`, `multipart_file`)
- One-shot AEAD flash cookies (`flash_set_cookie`, `flash_read` valid/tampered/expired, `flash_attach`, `flash_consume_resp`, `flash_render_html`)
- CSRF HTML helpers (`csrf_meta_tag`, `csrf_hidden_input`) and CSPRNG-salted PBKDF2-SHA256 / Argon2id password hashing & verification

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/pave` (allow: `alloc, rng`)

## Limits
- Overflow: checked

## Tests

### `test_form_errors_and_multipart_streaming() -> bool`

Verifies `FormErrors` validators, `errors_first`/`errors_has_field`, XSS-safe `errors_render_html`, RFC 9457 `errors_render_problem_json`, and zero-copy streaming `multipart/form-data` text and binary file parts.

### `test_field_errors_aria_and_validators() -> bool`

Verifies `errors_render_field_html`, `field_invalid_attrs`, `validate_url`, `validate_one_of`, `trim_ascii`, `form_bool`, `field_checked_attr`, and `field_selected_attr`.

### `test_flash_cookies_csrf_tags_and_password_kdf() -> bool`

Verifies `ext/pave/flash` roundtrip/tamper/expiry/consume/XSS-escaping, `csrf_meta_tag`/`csrf_hidden_input`, and `hash_password_pbkdf2` / `hash_password_argon2id` + `verify_password`.

### `test_csp_nonces_and_ops_metrics() -> bool`

Verifies `ext/pave/guard::{csp_nonce,csp_header_with_nonce}`, `ext/pave/hyper::pave_client_script_tag_nonce`, and `ext/pave/ops::{ops_new,ops_set_ready,ops_record_req,ops_prometheus_text}`.

### `test_webview_bridge_swap_and_actions() -> bool`

Verifies `ext/pave/webview::{webview_runtime_tags,webview_swap_js,webview_swap_outer_js,webview_swap_append_js,webview_swap_prepend_js,webview_swap_oob_js,webview_set_text_js,webview_toast_js,webview_theme_js,webview_action_name,webview_action_payload}` including safe JS escaping of quotes, backslashes, newlines, and `</script>` tags.

### `test_components_dropdown_and_confirm() -> bool`

Verifies `ext/pave/components::{pave_components_js,pave_dropdown_html,pave_confirm_html}` registration of `<pave-dropdown>` and `<pave-confirm>` plus strict XSS escaping of labels and confirmation messages.
