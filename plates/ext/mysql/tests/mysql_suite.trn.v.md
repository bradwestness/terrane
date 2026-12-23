# ext/mysql/tests/mysql_suite

Unit tests for `ext/mysql/auth` and `ext/mysql/wire` covering `caching_sha2_password` &
`mysql_native_password` scrambles, `Initial Handshake v10`, `SSLRequest`, `HandshakeResponse41`,
`OK`/`ERR` packets, `COM_STMT_EXECUTE` binary parameter encoding from `ext/sql/driver` TLV,
`ColumnDefinition41`, text & binary resultset rows (with 2-bit-offset NULL bitmaps), and `MSR1`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)
- `ext/mysql` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked

## Tests

### `test_auth_handshake_and_prepared_wire() -> bool`
Verifies `caching_sha2_password` & `mysql_native_password` scrambles, `Handshake v10` nonce
reassembly, `SSLRequest`, `HandshakeResponse41`, `OK`/`ERR` decoding, and `COM_STMT_EXECUTE`.

### `test_text_binary_rows_and_msr1() -> bool`
Verifies `ColumnDefinition41`, text and binary row decoding (including 2-bit-offset NULL
bitmaps and `LONGLONG`/`VAR_STRING`/`TINY` columns), and `MSR1` resultset readers.
