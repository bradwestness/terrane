# cli/gen/sql_spoke

SQL / Schema flavor spoke for `terrane gen db`. Parses human-reviewed Markdown `## Schema` +
`## Queries` specs, enforces read/write SQL capability separation and bind-placeholder arity,
and lowers directly into canonical `BDY1` Boundary IR (`cli/gen/ir`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `parse_sql_schema_to_ir(spec_md: bytes, plate_name: bytes, dialect_name: bytes) -> bytes`
Parses a `## Schema` + `## Queries` Markdown document into `[0x00][BDY1_ir...]` or `[0x01][err_msg]`.
Rejects unknown dialects, invalid identifiers, write SQL inside `### read` queries, and `:N`
placeholder indices exceeding declared query parameter counts.
- Returns `len(result) >= 1`

| spec_md | plate_name | dialect_name | returns |
| --- | --- | --- | --- |
| "" | "users_db" | "oracle" | "\x01unsupported SQL dialect (expected sqlite, postgres, mysql, or mssql)" |
| "## Queries\n### read bad()\n```sql\nDELETE FROM users\n```\n" | "users_db" | "sqlite" | "\x01read query 'bad' contains non-read-only SQL" |
