# ext/mysql/wire

Pure-Terrane, Z3-verified MySQL / MariaDB / TiDB binary wire protocol 4.1 codec (`Only: alloc`):
4-byte packet framing, `Initial Handshake v10`, `SSLRequest` STARTTLS, `HandshakeResponse41`,
`OK`/`ERR`/`EOF` packets, `COM_QUERY`, binary prepared statements (`COM_STMT_PREPARE`,
`COM_STMT_EXECUTE` accepting `ext/sql/driver` & `ext/cel/sql` TLV parameters, `COM_STMT_CLOSE`),
`ColumnDefinition41`, text & binary resultset row decoders (including 2-bit-offset NULL bitmaps),
and flat `MSR1` resultset readers.

## Constants
- `COM_QUIT = 1`
- `COM_INIT_DB = 2`
- `COM_QUERY = 3`
- `COM_PING = 14`
- `COM_STMT_PREPARE = 22`
- `COM_STMT_EXECUTE = 23`
- `COM_STMT_CLOSE = 25`
- `CAP_LONG_PASSWORD = 1`
- `CAP_LONG_FLAG = 4`
- `CAP_CONNECT_WITH_DB = 8`
- `CAP_PROTOCOL_41 = 512`
- `CAP_SSL = 2048`
- `CAP_TRANSACTIONS = 8192`
- `CAP_SECURE_CONNECTION = 32768`
- `CAP_PLUGIN_AUTH = 524288`
- `CAP_DEPRECATE_EOF = 16777216`
- `MYSQL_TYPE_TINY = 1`
- `MYSQL_TYPE_SHORT = 2`
- `MYSQL_TYPE_LONG = 3`
- `MYSQL_TYPE_NULL = 6`
- `MYSQL_TYPE_LONGLONG = 8`
- `MYSQL_TYPE_INT24 = 9`
- `MYSQL_TYPE_VARCHAR = 15`
- `MYSQL_TYPE_BIT = 16`
- `MYSQL_TYPE_NEWDECIMAL = 246`
- `MYSQL_TYPE_BLOB = 252`
- `MYSQL_TYPE_VAR_STRING = 253`
- `MYSQL_TYPE_STRING = 254`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `mysql_frame_packet(seq_id: int, payload: bytes) -> bytes`
Frames `payload` (`<= 16777215` bytes) with a 4-byte MySQL packet header (`[u24_le len][u8 seq_id]`).
- Returns `len(result) >= 4`

| seq_id | payload | returns |
| --- | --- | --- |
| 0 | "\x0e" | "\x01\x00\x00\x00\x0e" |
| 1 | "ab" | "\x02\x00\x00\x01ab" |

### `mysql_parse_header(hdr4: bytes) -> MysqlHeader`
Parses a 4-byte MySQL packet header (`[u24_le length][u8 seq_id]`), failing closed if `len(hdr4) < 4`.
- When `len(hdr4) < 4`, returns `not result.ok`

### `decode_handshake_v10(payload: bytes) -> MysqlHandshake`
Parses a MySQL `Initial Handshake Packet` (protocol version `10`), extracting `server_ver`,
`conn_id`, combined 32-bit `cap_flags`, 20-byte `auth_nonce`, and `auth_plugin`.
- When `len(payload) < 16`, returns `not result.ok`

### `encode_ssl_request(cap_flags: int) -> bytes`
Encodes a 32-byte MySQL `SSLRequest` packet with `CAP_SSL` (`2048`) and `utf8mb4` (`255`) charset.
- Returns `len(result) == 32`

### `encode_handshake_response41(user: bytes, auth_resp: bytes, database: bytes, plugin: bytes, cap_flags: int) -> bytes`
Encodes a MySQL `HandshakeResponse41` payload carrying `user`, length-prefixed `auth_resp`,
optional `database`, and `plugin` name.
- Returns `len(result) >= 34`

### `decode_ok_packet(payload: bytes) -> MysqlOk`
Decodes a MySQL `OK_Packet` (`0x00`, or `0xFE` with `len >= 7` under `CAP_DEPRECATE_EOF`),
extracting `affected_rows`, `last_insert_id`, `status_flags`, and `warnings`.
- When `len(payload) < 7`, returns `not result.ok`

### `decode_err_packet(payload: bytes) -> MysqlErr`
Decodes a MySQL `ERR_Packet` (`0xFF`), extracting `error_code`, 5-byte `sql_state`, and UTF-8 `message`.
- When `len(payload) < 3`, returns `not result.ok`

### `encode_com_query(sql: bytes) -> bytes`
Encodes a `COM_QUERY` (`0x03`) command payload.
- Returns `len(result) >= 1`

| sql | returns |
| --- | --- |
| "SELECT 1" | "\x03SELECT 1" |

### `encode_com_stmt_prepare(sql: bytes) -> bytes`
Encodes a `COM_STMT_PREPARE` (`0x16`) command payload.
- Returns `len(result) >= 1`

| sql | returns |
| --- | --- |
| "SELECT ?" | "\x16SELECT ?" |

### `decode_stmt_prepare_ok(payload: bytes) -> MysqlStmtPrep`
Decodes a `COM_STMT_PREPARE_OK` (`0x00`, 12 bytes) response returning `stmt_id`, `num_cols`,
`num_params`, and `warning_count`.
- When `len(payload) < 12`, returns `not result.ok`

### `encode_com_stmt_execute(stmt_id: int, params_tlv: bytes) -> bytes`
Encodes a `COM_STMT_EXECUTE` (`0x17`) binary protocol command carrying `stmt_id`, NULL bitmap,
`new_params_bind_flag = 1`, MySQL parameter types, and binary parameter values unpacked from
`ext/sql/driver` `params_tlv`.
- Returns `len(result) >= 10`

### `encode_com_stmt_close(stmt_id: int) -> bytes`
Encodes a 5-byte `COM_STMT_CLOSE` (`0x19`) command payload.
- Returns `len(result) == 5`

| stmt_id | returns |
| --- | --- |
| 1 | "\x19\x01\x00\x00\x00" |

### `decode_col_def41(payload: bytes) -> MysqlColDef`
Decodes a MySQL `ColumnDefinition41` packet extracting column `name`, `col_type`, and `flags`.
- When `len(payload) < 16`, returns `not result.ok`

### `decode_text_row_cells(payload: bytes, ncols: int) -> bytes`
Decodes a MySQL text protocol resultset row (`ncols` length-encoded strings or `0xFB` NULLs)
into packed cell entries (`"\x00" + cells` on success, `""` on error).

| payload | ncols | returns |
| --- | --- | --- |
| "" | 1 | "" |
| "\x02hi\xfb" | 2 | "\x00\x00\x02\x00\x00\x00hi\x01\x00\x00\x00\x00" |

### `decode_binary_row_cells(payload: bytes, ncols: int, col_types: bytes) -> bytes`
Decodes a MySQL binary protocol resultset row (`0x00` header + 2-bit-offset NULL bitmap +
typed binary values per `col_types`) into packed cell entries (`"\x00" + cells` on success,
`""` on error).

| payload | ncols | col_types | returns |
| --- | --- | --- | --- |
| "" | 1 | "\x08" | "" |
| "\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00" | 1 | "\x08" | "\x00\x00\x02\x00\x00\x0042" |

### `msr1_build(cols_packed: bytes, rows_packed: bytes, ncols: int, nrows: int) -> bytes`
Assembles packed column names (`[u32_le len][bytes]...`) and packed row cells
(`[u8 is_null][u32_le len][bytes]...`) into a flat O(1)-indexed `MSR1` resultset buffer.

| cols_packed | rows_packed | ncols | nrows | returns |
| --- | --- | --- | --- | --- |
| "" | "" | 0 | 0 | "" |
| "\x02\x00\x00\x00id" | "\x00\x02\x00\x00\x0042" | 1 | 1 | "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" |

### `msr1_col_count(msr1: bytes) -> int`
Returns the number of columns in `msr1` (`0..=128`).
- Returns `0 <= result <= 128`

| msr1 | returns |
| --- | --- |
| "" | 0 |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 1 |

### `msr1_row_count(msr1: bytes) -> int`
Returns the number of rows in `msr1` (`0..=4096`).
- Returns `0 <= result <= 4096`

| msr1 | returns |
| --- | --- |
| "" | 0 |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 1 |

### `msr1_col_name(msr1: bytes, col_idx: int) -> bytes`
Returns the UTF-8 name of column `col_idx` in `msr1`, or `""` if out of bounds.

| msr1 | col_idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | "id" |

### `msr1_cell_is_null(msr1: bytes, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` is SQL `NULL` or out of bounds.

| msr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | true |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | false |

### `msr1_cell_text(msr1: bytes, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 text of cell `(row_idx, col_idx)`, or `""` if `NULL` or out of bounds.

| msr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | "" |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | "42" |

### `msr1_cell_i64(msr1: bytes, row_idx: int, col_idx: int) -> int`
Parses the signed 64-bit integer value of cell `(row_idx, col_idx)`, or `0` if `NULL`/invalid.

| msr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "MSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | 42 |
