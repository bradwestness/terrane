# ext/sql/query

Pure, Z3-verified fluent dialect-aware parameterized SQL query builder (`Only: alloc`) over
`ext/sql/driver`. Every table and column identifier is validated and quoted via
`ext/sql/driver::sql_quote_ident` (rejecting SQL injection in identifiers with `ok == false`), and
every bound value is appended to the typed `params` TLV list with dialect-specific placeholders
(`?1` SQLite, `$1` Postgres, `?` MySQL, `@p1` MSSQL) — zero string interpolation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `Q_SELECT = 1`
- `Q_INSERT = 2`
- `Q_UPDATE = 3`
- `Q_DELETE = 4`
- `OP_EQ = 0`
- `OP_NE = 1`
- `OP_LT = 2`
- `OP_LE = 3`
- `OP_GT = 4`
- `OP_GE = 5`
- `OP_LIKE = 6`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Chain `sql_select` / `sql_insert` / `sql_update` / `sql_delete` with `sql_set_*`, `sql_where_*`, `sql_order_by`, `sql_limit_offset`, and finalize via `sql_build(q)` to obtain `{ ok, sql, params }` ready for `ext/sqlite`, `ext/postgres`, `ext/mysql`, or `ext/mssql`.

## Behavior

### `sql_select(dialect: int, table: bytes, cols_csv: bytes) -> SqlQuery`

Starts a `SELECT` query against `table` projecting comma-separated columns `cols_csv` (or `"*"`
when empty/star). Marks `valid == false` if `dialect` is unsupported or any identifier fails
`sql_quote_ident`.

- Returns `result.kind == 1`

### `sql_insert(dialect: int, table: bytes) -> SqlQuery`

Starts an `INSERT INTO <table>` query; populate column values with `sql_set_*`.

- Returns `result.kind == 2`

### `sql_update(dialect: int, table: bytes) -> SqlQuery`

Starts an `UPDATE <table> SET ...` query; populate updates with `sql_set_*` and predicates with
`sql_where_*`.

- Returns `result.kind == 3`

### `sql_delete(dialect: int, table: bytes) -> SqlQuery`

Starts a `DELETE FROM <table>` query; add predicates with `sql_where_*`.

- Returns `result.kind == 4`

### `sql_set_int(q: SqlQuery, col: bytes, val: int) -> SqlQuery`

Binds integer `val` to column `col` (in `INSERT` or `UPDATE`), incrementing `param_count` and
appending `PARAM_INT` to `q.params`.

- Returns `result.param_count >= q.param_count`

### `sql_set_text(q: SqlQuery, col: bytes, val: bytes) -> SqlQuery`

Binds UTF-8 text `val` to column `col` (in `INSERT` or `UPDATE`).

- Returns `result.param_count >= q.param_count`

### `sql_set_bool(q: SqlQuery, col: bytes, val: bool) -> SqlQuery`

Binds boolean `val` to column `col` (in `INSERT` or `UPDATE`).

- Returns `result.param_count >= q.param_count`

### `sql_set_null(q: SqlQuery, col: bytes) -> SqlQuery`

Binds `NULL` to column `col` (in `INSERT` or `UPDATE`).

- Returns `result.param_count >= q.param_count`

### `sql_where_int(q: SqlQuery, col: bytes, op: int, val: int) -> SqlQuery`

Appends an `AND <col> <op> :<N>` predicate comparing `col` against integer `val`.

- Returns `result.param_count >= q.param_count`

### `sql_where_text(q: SqlQuery, col: bytes, op: int, val: bytes) -> SqlQuery`

Appends an `AND <col> <op> :<N>` predicate comparing `col` against text `val`.

- Returns `result.param_count >= q.param_count`

### `sql_where_bool(q: SqlQuery, col: bytes, op: int, val: bool) -> SqlQuery`

Appends an `AND <col> <op> :<N>` predicate comparing `col` against boolean `val`.

- Returns `result.param_count >= q.param_count`

### `sql_where_is_null(q: SqlQuery, col: bytes, is_null: bool) -> SqlQuery`

Appends an `AND <col> IS NULL` (or `IS NOT NULL` when `is_null == false`) predicate.

- Returns `result.param_count == q.param_count`

### `sql_order_by(q: SqlQuery, col: bytes, desc: bool) -> SqlQuery`

Appends `<col> ASC` or `<col> DESC` to the `ORDER BY` clause.

- Returns `result.kind == q.kind`

### `sql_limit_offset(q: SqlQuery, limit: int, offset: int) -> SqlQuery`

Sets bounded `LIMIT` (`>= 0`, `-1` for unset) and `OFFSET` (`>= 0`, `-1` for unset) clauses.

- Returns `result.kind == q.kind`

### `sql_build(q: SqlQuery) -> BuiltSql`

Finalizes `q` into `{ ok, sql, params }` with dialect-specific placeholders (`?1`, `$1`, `?`,
`@p1`) and dialect-native pagination (`LIMIT/OFFSET` or MSSQL `OFFSET ... FETCH NEXT`). Returns
`ok == false` when `q` is invalid or `INSERT`/`UPDATE` has zero `SET` columns.

- Returns `(result.ok == false) or (len(result.sql) > 0 and len(result.params) >= 4)`
