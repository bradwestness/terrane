# std/text/tests/text_suite

Native Terrane unit tests for `std/text/str` covering trimming, search, case folding,
replacement, splitting, URL percent-decoding, signed 64-bit decimal round-trips (including `I64_MIN`/`I64_MAX`),
and UTC ISO-8601 calendar formatting across leap years.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Tests

### `test_text_ops_and_url_decode() -> bool`

Exercises `trim`, `starts_with`, `ends_with`, `contains`, `to_lower`, `to_upper`, `replace`, `split_count`, `split_at`, and `url_decode`.

### `test_i64_and_iso8601_edge_cases() -> bool`

Exercises `format_i64`, `is_valid_i64`, `parse_i64` (including `-9223372036854775808` and overflow rejection), and `format_iso8601_utc` across leap-year boundaries.
