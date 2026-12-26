# ext/postgres/wire

Pure, Z3-verified **PostgreSQL v3.0** wire-protocol message encoder and streaming backend frame
decoder (`Only: alloc`). Encodes `SSLRequest`, `StartupMessage`, SASL/password auth, Simple Query,
Extended Query (`Parse`/`Bind`/`Describe`/`Execute`/`Sync`), and `Terminate`; decodes backend
message framing, `ErrorResponse`, `RowDescription`, `DataRow`, and `CommandComplete`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `pg_params_new() -> PgParams`

Creates an empty positional parameter list (`$1..$N`) for Extended Query `Bind` messages.

### `pg_params_reset(p: PgParams) -> unit`

Resets `p` to zero parameters (`count = 0`) while keeping its underlying encoding buffer so callers
can reuse `PgParams` across queries without reallocating.

- Returns `p.count == 0`

### `pg_param_text(p: PgParams, val: bytes) -> unit`

Appends a non-NULL text parameter value to `p` (SQL-injection-safe wire length-prefixed framing).

### `pg_param_int(p: PgParams, val: int) -> unit`

Appends a signed 64-bit integer encoded as decimal text parameter to `p`.

### `pg_param_null(p: PgParams) -> unit`

Appends a SQL `NULL` parameter (`len = -1` on the wire) to `p`.

### `encode_ssl_request() -> bytes`

Encodes the 8-byte PostgreSQL `SSLRequest` negotiation frame (`0x00000008`, `80877103`).

- Returns `len(result) == 8`

### `encode_startup(user: bytes, database: bytes, app_name: bytes) -> bytes`

Encodes a PostgreSQL v3.0 (`196608`) `StartupMessage` with `user`, `database`, and
`application_name` parameters.

### `encode_password_msg(payload: bytes) -> bytes`

Encodes a `'p'` frontend authentication payload (cleartext password or `SASLResponse`).

### `encode_sasl_initial(mech: bytes, client_first: bytes) -> bytes`

Encodes a `'p'` `SASLInitialResponse` message naming `mech` (e.g. `"SCRAM-SHA-256"`) and
carrying `client_first`.

### `encode_simple_query(sql: bytes) -> bytes`

Encodes a `'Q'` Simple Query message.

### `encode_parse(stmt_name: bytes, sql: bytes) -> bytes`

Encodes a `'P'` Extended Query `Parse` message with inferred parameter OIDs.

### `encode_bind_text(portal: bytes, stmt_name: bytes, p: PgParams) -> bytes`

Encodes a `'B'` Extended Query `Bind` message with text format codes and positional parameters `p`.

### `encode_describe(kind_byte: int, name: bytes) -> bytes`

Encodes a `'D'` `Describe` message (`'P'` for portal or `'S'` for statement).

### `encode_execute(portal: bytes, max_rows: int) -> bytes`

Encodes an `'E'` `Execute` message (`max_rows = 0` means unlimited).

### `encode_sync() -> bytes`

Encodes the 5-byte `'S'` `Sync` message.

- Returns `len(result) == 5`

### `encode_flush() -> bytes`

Encodes the 5-byte `'H'` `Flush` message instructing the server to flush buffered query responses
without ending an Extended Query pipeline.

- Returns `len(result) == 5`

### `encode_close(kind_byte: int, name: bytes) -> bytes`

Encodes a `'C'` `Close` message for a prepared statement (`kind_byte = 83` `'S'`) or portal
(`kind_byte = 80` `'P'`).

- Returns `len(result) >= 7`

| kind_byte | name | returns |
| --- | --- | --- |
| 83 | "s0" | "C\x00\x00\x00\x08Ss0\x00" |

### `encode_terminate() -> bytes`

Encodes the 5-byte `'X'` `Terminate` message.

- Returns `len(result) == 5`

### `decode_msg(buf: bytes, off: int) -> PgMsg`

Decodes one PostgreSQL backend message (`1-byte tag + i32be len + payload`) starting at `off`.
Returns `need_more = true` if incomplete, `ok = false` if malformed, or `ok = true` with `tag`,
`body`, and `consumed`.

### `decode_msg_bounded(buf: bytes, off: int, end_pos: int) -> PgMsg`

Decodes one PostgreSQL backend message from `buf[off..end_pos)` without slicing `buf`, allowing
reusable flat receive buffers to track their active length separately from capacity.

- Given `0 <= off and off <= end_pos and end_pos <= len(buf)`
- Unchecked: `streaming PostgreSQL backend wire frame decoder over caller-bounded slice`

### `parse_error_message(body: bytes) -> bytes`

Extracts a human-readable `"SEVERITY [SQLSTATE]: message"` string from an `'E'` ErrorResponse body.

### `parse_row_desc_count(body: bytes) -> int`

Returns the column count from a `'T'` `RowDescription` payload.

### `parse_row_desc_col_name(body: bytes, col_idx: int) -> bytes`

Returns the 0-based column name from a `'T'` `RowDescription` payload (or empty bytes if out of range).

### `parse_data_row_count(body: bytes) -> int`

Returns the field count from a `'D'` `DataRow` payload.

### `parse_data_row_is_null(body: bytes, col_idx: int) -> bool`

Returns `true` iff 0-based field `col_idx` in `'D'` `DataRow` has wire length `-1` (`NULL`).

### `parse_data_row_field(body: bytes, col_idx: int) -> bytes`

Returns the raw bytes of 0-based field `col_idx` in `'D'` `DataRow` (or empty bytes if `NULL` / out of range).

### `parse_cmd_complete_rows(body: bytes) -> int`

Parses the trailing row count from a `'C'` `CommandComplete` tag (e.g. `"INSERT 0 1"` -> `1`,
`"UPDATE 3"` -> `3`, `"BEGIN"` -> `0`).
