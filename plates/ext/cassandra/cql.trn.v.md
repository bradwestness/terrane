# ext/cassandra/cql

Pure, Z3-verified **CQL Native Protocol v4** binary frame codec (`Only: alloc`): 9-byte frame
header encoder/decoder, `STARTUP`, `AUTH_RESPONSE` (SASL PLAIN), `QUERY`, `PREPARE`, `EXECUTE`
(binding `ext/sql/driver` TLV values with exact prepared CQL column types), `BATCH`, `ERROR`
and `RESULT` (`VOID`/`ROWS`/`PREPARED`/`SET_KEYSPACE`/`SCHEMA_CHANGE`) decoders, and flat
`CSR1` resultset readers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Constants
- `CQL_REQ_V4 = 4`
- `CQL_RESP_V4 = 132`
- `OP_ERROR = 0`
- `OP_STARTUP = 1`
- `OP_READY = 2`
- `OP_AUTHENTICATE = 3`
- `OP_OPTIONS = 5`
- `OP_SUPPORTED = 6`
- `OP_QUERY = 7`
- `OP_RESULT = 8`
- `OP_PREPARE = 9`
- `OP_EXECUTE = 10`
- `OP_BATCH = 13`
- `OP_AUTH_RESPONSE = 15`
- `OP_AUTH_SUCCESS = 16`
- `RES_VOID = 1`
- `RES_ROWS = 2`
- `RES_SET_KEYSPACE = 3`
- `RES_PREPARED = 4`
- `RES_SCHEMA_CHANGE = 5`
- `CL_ANY = 0`
- `CL_ONE = 1`
- `CL_QUORUM = 4`
- `CL_ALL = 5`
- `CL_LOCAL_QUORUM = 6`
- `CL_LOCAL_ONE = 10`
- `BATCH_LOGGED = 0`
- `BATCH_UNLOGGED = 1`
- `BATCH_COUNTER = 2`
- `TYPE_BIGINT = 2`
- `TYPE_BLOB = 3`
- `TYPE_BOOLEAN = 4`
- `TYPE_INT = 9`
- `TYPE_TEXT = 10`
- `TYPE_VARCHAR = 13`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `cql_frame(stream_id: int, opcode: int, body: bytes) -> bytes`
Wraps `body` in a 9-byte CQL v4 request frame header `[0x04][flags=0][stream i16_be][opcode u8][len i32_be]`.
- Returns `len(result) >= 9`

| stream_id | opcode | body | returns |
| --- | --- | --- | --- |
| 1 | 5 | "" | "\x04\x00\x00\x01\x05\x00\x00\x00\x00" |

### `cql_parse_header(hdr9: bytes) -> CqlHeader`
Parses a 9-byte CQL response frame header into `CqlHeader(ok, version, flags, stream_id, opcode, body_len)`.
- When `len(hdr9) < 9`, returns `not result.ok`

### `cql_prefix_end(flags: int, body: bytes) -> int`
Validates CQL v4 Section 2.2 response body prefixes indicated by `flags` (`0x02` Tracing UUID,
`0x04` Custom Payload, `0x08` Warnings), returning the byte offset where the opcode payload starts
or `-1` if any prefix is truncated or malformed.
- Returns `-1 <= result <= len(body)`

| flags | body | returns |
| --- | --- | --- |
| 0 | "\x00\x00\x00\x01" | 0 |
| 8 | "\x00\x01\x00\x02ok\x00\x00\x00\x01" | 6 |
| 2 | "\x01\x02" | -1 |

### `cql_strip_resp_prefixes(flags: int, body: bytes) -> bytes`
Strips any CQL v4 Section 2.2 response body prefixes indicated by `flags` (`0x02` 16-byte Tracing
UUID, `0x04` Custom Payload `[bytes map]`, and `0x08` Warning `[string list]`), returning the
opcode payload slice (or empty bytes if truncated).
- Returns `len(result) <= len(body)`

| flags | body | returns |
| --- | --- | --- |
| 0 | "\x00\x00\x00\x01" | "\x00\x00\x00\x01" |
| 8 | "\x00\x01\x00\x02ok\x00\x00\x00\x01" | "\x00\x00\x00\x01" |

### `cql_encode_startup(stream_id: int) -> bytes`
Encodes a CQL v4 `STARTUP` frame advertising `{"CQL_VERSION": "3.0.0"}`.
- Returns `len(result) >= 31`

### `cql_encode_auth_plain(stream_id: int, username: bytes, password: bytes) -> bytes`
Encodes a CQL v4 `AUTH_RESPONSE` frame carrying SASL PLAIN token `"\x00" + username + "\x00" + password`.
- Returns `len(result) >= 15`

### `cql_encode_query(stream_id: int, cql: bytes, consistency: int) -> bytes`
Encodes a CQL v4 `QUERY` frame with no bound values.
- Returns `len(result) >= 16`

### `cql_encode_prepare(stream_id: int, cql: bytes) -> bytes`
Encodes a CQL v4 `PREPARE` frame for `cql`.
- Returns `len(result) >= 13`

### `cql_encode_execute_tlv(stream_id: int, stmt_id: bytes, consistency: int, params_tlv: bytes, param_types: bytes) -> bytes`
Encodes a CQL v4 `EXECUTE` frame binding typed `ext/sql/driver` `params_tlv` values using the
2-byte-per-parameter CQL type IDs in `param_types` (defaulting `PARAM_INT` to 8-byte `bigint`
or 4-byte `int` when `param_types` indicates `TYPE_INT = 9`).
- Returns `len(result) >= 14`

### `cql_encode_batch(stream_id: int, batch_type: int, cql_lines: bytes, consistency: int) -> bytes`
Encodes a CQL v4 `BATCH` frame (`BATCH_LOGGED`/`BATCH_UNLOGGED`/`BATCH_COUNTER`) containing
newline-delimited non-empty CQL statements from `cql_lines`.
- Returns `len(result) >= 15`

### `cql_decode_error(body: bytes) -> CqlError`
Decodes a CQL `ERROR` (`0x00`) response body into `CqlError(ok, code, msg)`.
- When `len(body) < 6`, returns `not result.ok`

### `cql_decode_result(body: bytes) -> CqlDecodedResult`
Decodes a CQL `RESULT` (`0x08`) response body (`VOID`, `ROWS`, `SET_KEYSPACE`, `PREPARED`, or
`SCHEMA_CHANGE`) into `CqlDecodedResult` carrying either `csr1` resultset bytes or prepared
`stmt_id` + `param_types`.
- When `len(body) < 4`, returns `not result.ok`

### `csr1_col_count(csr1: bytes) -> int`
Returns the number of columns in `csr1` (`0..=128`).
- Returns `0 <= result <= 128`

| csr1 | returns |
| --- | --- |
| "" | 0 |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a\x01" | 1 |

### `csr1_row_count(csr1: bytes) -> int`
Returns the number of rows in `csr1` (`0..=4096`).
- Returns `0 <= result <= 4096`

| csr1 | returns |
| --- | --- |
| "" | 0 |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a\x01" | 1 |

### `csr1_col_name(csr1: bytes, col_idx: int) -> bytes`
Returns the UTF-8 column name at 0-based `col_idx` in `csr1`, or `""` if out of bounds.

| csr1 | col_idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a\x01" | 0 | "a" |

### `csr1_cell_is_null(csr1: bytes, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` in `csr1` is CQL `NULL` or out of bounds.

| csr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | true |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a\x01" | 0 | 0 | false |

### `csr1_cell_text(csr1: bytes, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 string bytes of cell `(row_idx, col_idx)` in `csr1` (or `""` if NULL/OOB).

| csr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | "" |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x0d\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00ahi" | 0 | 0 | "hi" |

### `csr1_cell_i64(csr1: bytes, row_idx: int, col_idx: int) -> int`
Returns the decoded signed 64-bit integer value of cell `(row_idx, col_idx)` in `csr1` (supporting
big-endian 8-byte `bigint`, 4-byte `int`, 2-byte `smallint`, and 1-byte `tinyint`), or `0`.

| csr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x09\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00a\x00\x00\x00\x2a" | 0 | 0 | 42 |

### `csr1_cell_bool(csr1: bytes, row_idx: int, col_idx: int) -> bool`
Returns the decoded boolean value of cell `(row_idx, col_idx)` in `csr1`, or `false`.

| csr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | false |
| "CSR1\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x04\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a\x01" | 0 | 0 | true |
