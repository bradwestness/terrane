# ext/cel/sql

Schema-checked CEL-to-SQL `WHERE` predicate compiler (`Only: alloc`). Compiles validated `CEL1`
expressions against a declared column schema (`"col:int\nname:text\nactive:bool\n"`) into
dialect-safe parameterized SQL (`?1`/`$1`/`?`/`@p1` via `ext/sql/driver`) plus a typed
`ext/sql/driver` parameter TLV. Fails closed on undeclared columns, type mismatches, or
unsupported constructs — structurally eliminating SQL injection while keeping exact parity with
in-memory `ext/cel/eval` mock evaluation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Always prefer `compile_where(cel_expr, schema_cols, dialect)` over string-interpolated SQL `WHERE` clauses: enforces a column allowlist and outputs dialect-native placeholders (`$1`/`?`/`@p1`) + typed TLV params (`ext/sql/driver`) with zero SQL injection risk.

## Behavior

### `compile_where(cel_expr: bytes, schema_cols: bytes, dialect: int) -> bytes`
Compiles `cel_expr` against `schema_cols` for `dialect` (`1`=sqlite, `2`=postgres, `3`=mysql,
`4`=mssql, `5`=clickhouse `{pN:Type}`, `6`=cassandra CQL `?`). Returns
`"\x00" + [u32 sql_len][sql][u32 params_len][params_tlv]` on success, or `"\x01<reason>"` on failure.
- Returns `len(result) >= 1`

| cel_expr | schema_cols | dialect | returns |
| --- | --- | --- | --- |
| "id == 1" | "id:int\n" | 99 | "\x01unsupported SQL dialect" |
| "evil == 1" | "id:int\n" | 1 | "\x01unknown schema column" |
| "id == 'oops'" | "id:int\n" | 1 | "\x01CEL SQL type mismatch" |

### `where_is_ok(compiled: bytes) -> bool`
Returns `true` iff `compiled` succeeded (`compiled[0] == 0`).

| compiled | returns |
| --- | --- |
| "\x00\x01\x00\x00\x00x\x00\x00\x00\x00" | true |
| "\x01err" | false |

### `where_sql(compiled: bytes) -> bytes`
Extracts the compiled parameterized SQL `WHERE` clause from a successful `compile_where` result.

| compiled | returns |
| --- | --- |
| "\x00\x03\x00\x00\x00a=1\x00\x00\x00\x00" | "a=1" |
| "\x01err" | "" |

### `where_params(compiled: bytes) -> bytes`
Extracts the typed `ext/sql/driver` parameter TLV from a successful `compile_where` result.

| compiled | returns |
| --- | --- |
| "\x00\x01\x00\x00\x00x\x04\x00\x00\x00\x00\x00\x00\x00" | "\x00\x00\x00\x00" |
| "\x01err" | "" |

### `where_error(compiled: bytes) -> bytes`
Extracts the error reason from a failed `compile_where` result, or `""` on success.

| compiled | returns |
| --- | --- |
| "\x01bad col" | "bad col" |
| "\x00ok" | "" |
