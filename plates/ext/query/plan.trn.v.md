# ext/query/plan

Unified, Z3-verified `QueryPlan` IR (`Only: alloc`) for column-projected, CEL-filtered,
allowlist-ordered, bounded-pagination queries across SQL dialects (`ext/sql/driver` + `ext/cel/sql`)
and in-memory JSON collections (`ext/cel/eval`). Eliminates `SELECT *` over-fetching, SQL injection,
unbounded page scans, and N+1 relation fetches via batched `IN (...)` compilation.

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

## Constants
- `DEFAULT_LIMIT = 50`
- `MAX_LIMIT_HARD = 1000`
- `MAX_SELECT_COLS = 64`
- `MAX_ORDER_COLS = 8`
- `MAX_BATCH_IDS = 500`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Canonical shared `QueryPlan` lowering target for REST (`parse_rest_query`), GraphQL (`ext/graphql/core::gql_to_query_plan`), and OData v4 (`ext/odata/core::parse_odata_query`).
- Always compile through `plan_to_sql` / `plan_to_count_sql` / `plan_to_batch_in_sql` against an explicit `"col:type\n..."` schema allowlist so SQL queries select only requested columns and bind all filter literals via typed TLV params.

## Behavior

### `plan_new(resource: bytes, select_csv: bytes, filter_cel: bytes, order_by: bytes, limit: int, offset: int, include_count: bool, expand: bytes) -> QueryPlan`
Constructs a `QueryPlan` struct with normalized non-negative `limit` and `offset`.
- Returns `result.limit >= 0 and result.offset >= 0`

### `plan_clamp(plan: QueryPlan, default_limit: int, max_limit: int) -> QueryPlan`
Returns a copy of `plan` with `limit` clamped into `1..=min(max_limit, MAX_LIMIT_HARD)` (falling
back to `default_limit` / `DEFAULT_LIMIT` when `plan.limit <= 0`) and `offset` clamped to `>= 0`.
- Returns `1 <= result.limit <= MAX_LIMIT_HARD and result.offset >= 0`

### `parse_rest_query(resource: bytes, raw_query: bytes, default_select_csv: bytes, default_limit: int, max_limit: int) -> QueryPlan`
Parses URL query parameters (`fields` or `select`, `filter`, `sort` or `order_by`, `limit`,
`offset`, `count`, `expand`) into a clamped `QueryPlan`.
- Returns `1 <= result.limit <= MAX_LIMIT_HARD and result.offset >= 0`

### `plan_to_sql(plan: QueryPlan, table: bytes, schema_cols: bytes, dialect: int) -> bytes`
Compiles `plan` against `table` and `"col:type\n..."` `schema_cols` for SQL `dialect` (`1..=6`
from `ext/sql/driver`). Rejects empty projections, `*`, undeclared columns, invalid `order_by`
directions/columns, or invalid CEL filters. Returns
`"\x00" + [u32 sql_len][sql][u32 params_len][params_tlv]` on success or `"\x01<reason>"` on error.
- Returns `len(result) >= 1`

### `plan_to_count_sql(plan: QueryPlan, table: bytes, schema_cols: bytes, dialect: int) -> bytes`
Compiles `SELECT COUNT(*) AS total FROM <table> [WHERE ...]` using the plan's CEL filter against
`schema_cols` and `dialect`. Returns `"\x00" + [u32 sql_len][sql][u32 params_len][params_tlv]` or
`"\x01<reason>"`.
- Returns `len(result) >= 1`

### `plan_to_batch_in_sql(table: bytes, select_csv: bytes, fk_col: bytes, ids_csv: bytes, schema_cols: bytes, dialect: int) -> bytes`
Compiles an N+1-free batched DataLoader query `SELECT <select_csv> FROM <table> WHERE <fk_col> IN (...)`
with typed bound parameters (up to `MAX_BATCH_IDS`), returning the same framed result as `plan_to_sql`.
- Returns `len(result) >= 1`

### `plan_sql_is_ok(compiled: bytes) -> bool`
Returns `true` iff `compiled` succeeded (`compiled[0] == 0`).

| compiled | returns |
| --- | --- |
| "\x00\x01\x00\x00\x00x\x00\x00\x00\x00" | true |
| "\x01bad" | false |

### `plan_sql_text(compiled: bytes) -> bytes`
Extracts the compiled parameterized SQL statement from a successful `plan_to_*` result, or `""`.

| compiled | returns |
| --- | --- |
| "\x00\x03\x00\x00\x00a=1\x00\x00\x00\x00" | "a=1" |
| "\x01err" | "" |

### `plan_sql_params(compiled: bytes) -> bytes`
Extracts the typed `ext/sql/driver` parameter TLV from a successful `plan_to_*` result, or `""`.

| compiled | returns |
| --- | --- |
| "\x00\x01\x00\x00\x00x\x04\x00\x00\x00\x00\x00\x00\x00" | "\x00\x00\x00\x00" |
| "\x01err" | "" |

### `plan_sql_error(compiled: bytes) -> bytes`
Extracts the error reason from a failed `plan_to_*` result, or `""` on success.

| compiled | returns |
| --- | --- |
| "\x01unknown column" | "unknown column" |
| "\x00ok" | "" |

### `plan_eval_json_array(plan: QueryPlan, rows_json: bytes) -> bytes`
Evaluates `plan` directly in memory over a JSON array of row objects (`rows_json`), applying
`plan.filter_cel` via `ext/cel/eval::eval_json_bool`, projecting only `plan.select_csv` fields,
and slicing `offset`/`limit`. Returns `"\x00" + json_array` on success or `"\x01<reason>"` on error.
- Returns `len(result) >= 1`
