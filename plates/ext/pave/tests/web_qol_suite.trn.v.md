# ext/pave/tests/web_qol_suite

Native `Only: alloc` test suite verifying Pave 1.2.0 Web QoL batteries:
- Typed query extractors (`query_int_clamped`, `query_bool`, `query_one_of`) and `pave_paginate` / `pave_pagination_html`
- Route-table introspection (`routes_describe`) and local-dev vs production error diagnostics (`dev_error_page_html`)
- Hardened upload sniffing, validation, and content-addressed BLAKE3 naming (`upload_sniff_kind`, `upload_validate`, `upload_content_name`)
- Bounded background `JobQueue` lifecycle: enqueue, periodic reschedule, claim earliest due, fail with exponential backoff -> `JOB_DEAD`, `jobs_requeue_dead`, and `jobs_stats`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/pave` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_query_extractors_and_pagination() -> bool`

Verifies `query_int_clamped`, `query_bool`, `query_one_of`, `pave_paginate`, and XSS-safe `pave_pagination_html`.

### `test_routes_describe_and_dev_error_page() -> bool`

Verifies `routes_describe` formatting and that `dev_error_page_html` shows routes + detail in dev mode while stripping them in production mode and escaping `<script>`.

### `test_upload_sniff_validate_and_content_name() -> bool`

Verifies magic-byte sniffing for PNG/JPEG/WebP/GIF/PDF/text/unknown, size/mask rejection in `upload_validate`, and deterministic path-safe `<32-hex><ext>` names in `upload_content_name`.

### `test_job_queue_lifecycle_backoff_periodic_and_dead_letter() -> bool`

Verifies `jobs_new`, `jobs_enqueue`, `jobs_enqueue_periodic`, earliest-due `jobs_claim_due`, `jobs_fail` exponential backoff -> `JOB_DEAD`, `jobs_requeue_dead`, `jobs_complete` periodic reschedule, and `jobs_stats`.
