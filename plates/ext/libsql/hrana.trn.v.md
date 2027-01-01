# ext/libsql/hrana

Pure, Z3-verified Turso / libSQL Hrana v2 HTTP pipeline JSON codec (`Only: alloc`): encodes
SQLite statements + `ext/sql/driver` typed TLV parameters into `/v2/pipeline` requests, validates
and unwraps first-statement results, counts rows, and extracts cell values.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `libsql_encode_pipeline_req(sql: bytes, params_tlv: bytes) -> bytes`
Encodes `sql` and optional `ext/sql/driver` `params_tlv` into a Hrana v2 `/v2/pipeline` JSON body
(`{"requests":[{"type":"execute","stmt":{"sql":...,"args":[...]}},{"type":"close"}]}`). Returns
`""` if `sql` is empty.

| sql | params_tlv | returns |
| --- | --- | --- |
| "SELECT 1" | "" | "{\"requests\":[{\"type\":\"execute\",\"stmt\":{\"sql\":\"SELECT 1\",\"args\":[]}},{\"type\":\"close\"}]}" |
| "SELECT ?1" | "\x01\x00\x00\x00\x02\x02\x00\x00\x00hi" | "{\"requests\":[{\"type\":\"execute\",\"stmt\":{\"sql\":\"SELECT ?1\",\"args\":[{\"type\":\"text\",\"value\":\"hi\"}]}},{\"type\":\"close\"}]}" |
| "" | "" | "" |

### `libsql_extract_first_result(resp_json: bytes) -> bytes`
Validates a Hrana `/v2/pipeline` JSON response and extracts `results[0].response.result` as
`"\x00" + result_obj_json`, or `"\x01<reason>"` if malformed or `results[0].type == "error"`.
- Returns `len(result) >= 1`

| resp_json | returns |
| --- | --- |
| "{\"results\":[{\"type\":\"ok\",\"response\":{\"type\":\"execute\",\"result\":{\"cols\":[],\"rows\":[[{\"type\":\"integer\",\"value\":\"7\"}]]}}}]}" | "\x00{\"cols\":[],\"rows\":[[{\"type\":\"integer\",\"value\":\"7\"}]]}" |
| "{\"results\":[{\"type\":\"error\",\"error\":{\"message\":\"no such table\"}}]}" | "\x01no such table" |
| "bad" | "\x01invalid Hrana JSON response" |

### `libsql_row_count(result_obj_json: bytes) -> int`
Returns the number of rows in a Hrana `result` JSON object, or `0` if invalid/absent.
- Returns `result >= 0`

| result_obj_json | returns |
| --- | --- |
| "{\"cols\":[],\"rows\":[[{\"type\":\"integer\",\"value\":\"1\"}],[{\"type\":\"integer\",\"value\":\"2\"}]]}" | 2 |
| "{}" | 0 |

### `libsql_cell_value(result_obj_json: bytes, row_idx: int, col_idx: int) -> bytes`
Extracts the string `"value"` of cell `rows[row_idx][col_idx]` from a Hrana `result` JSON object,
returning `""` if null, absent, or out of bounds.

| result_obj_json | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "{\"rows\":[[{\"type\":\"integer\",\"value\":\"42\"},{\"type\":\"text\",\"value\":\"ada\"}]]}" | 0 | 0 | "42" |
| "{\"rows\":[[{\"type\":\"integer\",\"value\":\"42\"},{\"type\":\"text\",\"value\":\"ada\"}]]}" | 0 | 1 | "ada" |
| "{\"rows\":[[{\"type\":\"null\"}]]}" | 0 | 0 | "" |

### `libsql_parse_result(result_obj_json: bytes) -> LibsqlTable`
Single-pass `O(R·C)` parser indexing all Hrana `rows` into a flat `LibsqlTable` for `O(1)`
indexed cell access via `libsql_table_cell`.
- Returns `result.rows >= 0 and result.cols >= 0`
- Unchecked: `constructs LibsqlTable flat index over Hrana JSON rows; covered by libsql tests`

### `libsql_table_rows(t: LibsqlTable) -> int`
Returns the number of indexed rows in `t` (`>= 0`).
- Returns `result == t.rows or result == 0`
- Unchecked: `reads row count field of LibsqlTable`

### `libsql_table_cols(t: LibsqlTable) -> int`
Returns the number of indexed columns per row in `t` (`>= 0`).
- Returns `result == t.cols or result == 0`
- Unchecked: `reads column count field of LibsqlTable`

### `libsql_table_cell(t: LibsqlTable, row_idx: int, col_idx: int) -> bytes`
Returns the unescaped cell value at `(row_idx, col_idx)` in `O(1)`, or `""` if null or out of bounds.
- Returns `len(result) >= 0`
- Unchecked: `reads O(1) indexed cell slice from LibsqlTable`
