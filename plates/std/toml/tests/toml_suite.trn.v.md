# std/toml/tests/toml_suite

Native unit tests for `std/toml/parser`: sections, dotted/quoted keys, escaped basic strings,
literal strings, decimal/underscore/hex integers, booleans, inline and multi-line arrays, comments,
and syntax error reporting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/toml` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_toml_full_doc() -> bool`

Parses a multi-section TOML document exercising strings, escapes, literal strings, integers,
underscores, hex, booleans, arrays, comments, and dotted keys.

### `test_toml_errors() -> bool`

Verifies malformed TOML inputs return `toml_ok(doc) == false` with non-zero error line.
