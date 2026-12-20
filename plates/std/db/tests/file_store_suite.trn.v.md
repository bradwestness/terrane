# std/db/tests/file_store_suite

Native Terrane unit tests for `std/db/file_store` `"TKV1"` binary-safe codec primitives
(`buf_put`, `buf_get`, `buf_has`, `buf_delete`, `buf_list_prefix`, `buf_count_prefix`,
embedded NUL/newline payloads, and truncated-tail resilience).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/db` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Tests

### `test_tkv1_codec_roundtrip_and_prefix() -> bool`

Exercises binary-safe `buf_put`, in-place update, `buf_delete`, `buf_list_prefix`, `buf_count_prefix`, and truncated-record safety.
