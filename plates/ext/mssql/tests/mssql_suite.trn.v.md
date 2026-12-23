# ext/mssql/tests/mssql_suite

Unit tests for `ext/mssql/utf16` and `ext/mssql/tds` covering UTF-8 <-> UTF-16LE surrogate pairs,
`LOGIN7` password obfuscation, multi-packet TDS framing, `PRELOGIN`, `LOGIN7` SQL Auth & Entra ID
`FEDAUTH`, `sp_executesql` RPC parameter encoding, and tabular token stream decoding
(`COLMETADATA`, `ROW`, `NBCROW`, `PLP`, `ENVCHANGE`, `LOGINACK`, `ERROR`, `DONE`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)
- `ext/mssql` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked

## Tests

### `test_utf16_and_tds_framing() -> bool`
Verifies UTF-8 <-> UTF-16LE roundtrip (including supplementary emoji surrogate pairs), MS-TDS
`LOGIN7` password obfuscation, multi-packet TDS chunking with `STATUS_EOM`, `PRELOGIN`,
`LOGIN7` SQL Auth & `FEDAUTH`, and `sp_executesql` RPC framing.

### `test_tds_token_stream_row_nbcrow_plp_and_envchange() -> bool`
Verifies `decode_tds_tokens` and `TSR1` readers across `COLMETADATA`, `ROW` (`INTN` + `PLP`
`NVARCHAR(MAX)`), `NBCROW` NULL bitmaps, `ENVCHANGE` transaction descriptors, `LOGINACK`, and
fail-closed `ERROR` token handling.
