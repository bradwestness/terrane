# ext/pave/tests/static_suite

Native Terrane unit tests for `ext/pave/static` (path-traversal rejection, RFC 9110 byte-range
parsing, BLAKE3 ETag matching, MIME inference) and `ext/pave/attrs` HTMX SSE attribute builders.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/html` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_static_path_range_and_sse_attrs() -> bool`

Verifies `static_resolve_safe_path` traversal/dotfile/percent-encoded rejections,
`static_parse_range` (normal, open-ended, suffix, clamped, unsatisfiable), `static_file_etag`,
`static_etag_matches`, `static_mime_type`, and `hx_ext`/`sse_connect`/`sse_swap`/`sse_close`.
