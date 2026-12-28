# ext/query

Unified, Z3-verified `QueryPlan` + `CEL1` query compiler (`Only: alloc`) shared across REST,
GraphQL (`ext/graphql`), and OData v4 (`ext/odata`). Compiles projected column sets, canonical
CEL filters (`ext/cel/sql`), allowlisted `ORDER BY` clauses, clamped `LIMIT`/`OFFSET` pagination,
and N+1-free batched `IN (...)` DataLoader lookups into dialect-safe parameterized SQL across
SQLite, PostgreSQL, MySQL, MSSQL, ClickHouse, and Cassandra — never emitting `SELECT *`. Also
includes an env-gated zero-CDN OpenAPI 3.1 Explorer and `.http` companion file generator.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
