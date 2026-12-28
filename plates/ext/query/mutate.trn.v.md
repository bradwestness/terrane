# ext/query/mutate

Pure `Only: alloc`, Z3-verified parameterized SQL mutation compiler (`INSERT`, `UPDATE`, `DELETE`)
shared across GraphQL mutations (`ext/graphql`), OData v4 writes (`ext/odata`), and REST APIs.
Enforces strict `"col:type\n..."` writable-column allowlists, type-checked JSON binding via
`ext/sql/driver` TLV parameters, mandatory `WHERE` CEL predicates on `UPDATE`/`DELETE` (preventing
accidental full-table mutations and enabling Row-Level Security pushdown), and optional
column-projected `RETURNING <cols>` clauses (never `RETURNING *`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Always compile GraphQL mutations and OData `POST`/`PATCH`/`DELETE` payloads against an explicit `writable_schema` (excluding immutable server-owned columns like `id` or `owner_id`) and combine key predicates with `ext/query/auth::rls_combine_cel` before calling `plan_to_update_sql` or `plan_to_delete_sql`.

## Behavior

### `plan_to_insert_sql(table: bytes, payload_json: bytes, writable_schema: bytes, returning_csv: bytes, dialect: int) -> bytes`
Compiles a JSON object `payload_json` into a dialect-safe parameterized `INSERT INTO <table> (...) VALUES (...) [RETURNING ...]`
statement + typed `ext/sql/driver` TLV params (using the same framed format as `ext/query/plan::plan_to_sql`).
Fails closed on empty payloads, non-writable columns, type mismatches, or invalid `returning_csv`.
- Returns `len(result) >= 1`

### `plan_to_update_sql(table: bytes, payload_json: bytes, writable_schema: bytes, filter_cel: bytes, full_schema: bytes, returning_csv: bytes, dialect: int) -> bytes`
Compiles a JSON object `payload_json` and mandatory CEL predicate `filter_cel` into a dialect-safe
parameterized `UPDATE <table> SET ... WHERE ... [RETURNING ...]` statement + combined typed TLV params.
Fails closed if `filter_cel` is empty, any payload key is not in `writable_schema`, or types mismatch.
- Returns `len(result) >= 1`

### `plan_to_delete_sql(table: bytes, filter_cel: bytes, full_schema: bytes, returning_csv: bytes, dialect: int) -> bytes`
Compiles a mandatory CEL predicate `filter_cel` into a dialect-safe parameterized
`DELETE FROM <table> WHERE ... [RETURNING ...]` statement + typed TLV params. Fails closed if
`filter_cel` is empty.
- Returns `len(result) >= 1`
