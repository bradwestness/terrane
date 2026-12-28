# ext/query/tests/query_suite

Unit tests for `ext/query/{plan,rest_docs}` verifying column-projected SQL compilation across
dialects (zero `SELECT *`), CEL filter lowering, allowlisted `ORDER BY`, bounded pagination,
batched `IN (...)` DataLoader SQL, in-memory JSON evaluation, fail-closed prod Explorer gating,
and `.http` companion generation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_plan_sql_projection_and_dialects() -> bool`
Verifies `plan_to_sql`, `plan_to_count_sql`, `plan_to_batch_in_sql`, and fail-closed rejection of
`SELECT *`, undeclared columns, SQL injection in `order_by`, and invalid filters.

### `test_plan_in_memory_json_and_rest_docs() -> bool`
Verifies `parse_rest_query`, `plan_eval_json_array` (projection + CEL filtering + pagination),
fail-closed `render_openapi_explorer`, and `format_http_requests_file`.

### `test_auth_rls_and_mutations() -> bool`
Verifies operation/field-level CEL authorization (`api_check_op_policy`, `api_check_fields_policy`),
parenthesized RLS pushdown (`plan_with_rls_filter`, `rls_combine_cel`), and parameterized
`INSERT`/`UPDATE`/`DELETE` SQL compilation with `RETURNING` and fail-closed guardrails.
