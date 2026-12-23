# std/cel/tests/ast_suite

Unit tests for `std/cel/ast` verifying lexing, operator precedence, string escapes/raw literals,
hex integers, `has()` macro rewrite, list/map literals, comprehension macros, and DAG validation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_parse_and_validate_ast() -> bool`
Verifies `parse_cel`, `cel_validate`, operator precedence, integer/string decoding, and error
rejection on malformed CEL expressions.
