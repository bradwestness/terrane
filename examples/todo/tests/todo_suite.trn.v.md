# todo/tests/todo_suite

Native Terrane unit tests for `todo/domain` and `todo/web` covering title validation, key
formatting, JSON serialization, form URL decoding, and query filter parsing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `todo` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_domain_validation_and_format() -> bool`

Verifies title trimming/validation, key generation, and JSON serialization.

### `test_web_form_and_filter_helpers() -> bool`

Verifies URL-encoded form parsing and query filter extraction.
