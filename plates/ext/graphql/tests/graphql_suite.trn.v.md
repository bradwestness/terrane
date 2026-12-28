# ext/graphql/tests/graphql_suite

Unit tests for `ext/graphql/{core,playground,http}` verifying SDL validation, gated `__schema`
introspection, column-projected query parsing + alias resolution + `$variable` substitution,
depth/complexity DoS caps, direct lowering into `ext/query/plan::plan_to_sql` (zero `SELECT *`),
and fail-closed Playground/introspection HTTP routes.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/graphql` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_gql_parse_variables_and_sql_projection() -> bool`
Verifies GraphQL query parsing with aliases, `$variables`, `where:` CEL pushdown, nested `expand`
detection, and column-projected SQL generation with zero `SELECT *`.

### `test_gql_depth_complexity_introspection_and_playground() -> bool`
Verifies fail-closed depth and node-count limits, gated `__schema` introspection (`403` when
disabled, `200` with types when enabled), and fail-closed Playground + `/sdl` HTTP envelopes.

### `test_gql_mutations_and_auth() -> bool`
Verifies GraphQL `mutation` parsing with inline `input: { ... }`, `$input` variables, and scalar
arguments, plus lowering into `ext/query/mutate::plan_to_insert_sql` and `ext/query/auth`.
