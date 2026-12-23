# ext/cel/tests/cel_suite

Unit tests for `ext/cel/{eval,sql,http}` verifying JSON evaluation, nested comprehension macros,
step-budget DoS bounds, dialect-safe SQL `WHERE` compilation with typed parameter TLV, and
fail-closed HTTP ABAC policy checks.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/cel` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_eval_macros_and_budget() -> bool`
Verifies nested macros, `in`, string/list concatenation, `self` binding, and step-budget exhaustion.

### `test_sql_where_dialects_and_injection_guard() -> bool`
Verifies CEL-to-SQL `WHERE` compilation across all 4 dialects (`?1`/`$1`/`?`/`@p1`), LIKE wildcard
escaping, `IS NULL`/`IN`, and fail-closed rejection of unknown columns and type mismatches.

### `test_http_abac_policies() -> bool`
Verifies declarative HTTP ABAC/RBAC CEL policies and fail-closed error handling.
