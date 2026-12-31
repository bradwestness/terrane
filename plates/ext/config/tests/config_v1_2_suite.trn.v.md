# ext/config/tests/config_v1_2_suite

Native test suite for `ext/config/parse` (`parse_duration_ms`, `parse_byte_size`,
`is_valid_http_url`, `config_dump_row`, `config_dump_redacted`).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/config` (allow: `alloc`)

## Tests

### `test_config_parsers_and_redacted_dump() -> bool`
Verifies duration/byte-size/URL parsing and redacted startup configuration table formatting.
