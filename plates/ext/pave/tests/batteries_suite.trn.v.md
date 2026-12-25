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

### `test_flash_cookies_csrf_tags_and_password_kdf() -> bool`

Verifies `ext/pave/flash` roundtrip/tamper/expiry/consume/XSS-escaping, `csrf_meta_tag`/`csrf_hidden_input`, and `hash_password_pbkdf2` / `hash_password_argon2id` + `verify_password`.

### `test_csp_nonces_and_ops_metrics() -> bool`

Verifies `ext/pave/guard::{csp_nonce,csp_header_with_nonce}`, `ext/pave/hyper::pave_client_script_tag_nonce`, and `ext/pave/ops::{ops_new,ops_set_ready,ops_record_req,ops_prometheus_text}`.
