# ext/mssql/tds

Pure-Terrane, Z3-verified Microsoft SQL Server & Azure SQL **MS-TDS 8.0 / 7.4** wire protocol
codec (`Only: alloc`): 8-byte TDS packet framing/chunking, `PRELOGIN` encryption negotiation,
`LOGIN7` SQL Auth & Microsoft Entra ID OAuth (`FEDAUTH` Feature Extension `0x02`),
`ALL_HEADERS` transaction descriptors, `SQL_BATCH` (`0x01`), parameterized `sp_executesql` RPC
(`0x03`, `ProcID = 0x000A`) accepting `ext/sql/driver` TLV parameters, and full tabular token
stream decoding (`COLMETADATA`, `ROW`, `NBCROW`, `PLP`, `DONE`, `ERROR`, `LOGINACK`, `ENVCHANGE`)
into flat `TSR1` resultsets.

## Constants
- `TDS_SQL_BATCH = 1`
- `TDS_RPC = 3`
- `TDS_TABULAR_RESULT = 4`
- `TDS_ATTENTION = 6`
- `TDS_LOGIN7 = 16`
- `TDS_PRELOGIN = 18`
- `STATUS_NORMAL = 0`
- `STATUS_EOM = 1`
- `STATUS_RESET_CONN = 8`
- `ENCRYPT_OFF = 0`
- `ENCRYPT_ON = 1`
- `ENCRYPT_NOT_SUP = 2`
- `ENCRYPT_REQ = 3`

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

### `tds_frame_packets(pkt_type: int, payload: bytes, max_pkt_size: int, start_pkt_id: int) -> bytes`
Frames `payload` into one or more 8-byte-headered MS-TDS packets of at most `max_pkt_size` bytes
(clamped to `512..=32768`), setting `STATUS_EOM` (`1`) on the final packet.
- Returns `len(result) >= 8`

| pkt_type | payload | max_pkt_size | start_pkt_id | returns |
| --- | --- | --- | --- | --- |
| 18 | "" | 4096 | 1 | "\x12\x01\x00\x08\x00\x00\x01\x00" |
| 1 | "ab" | 4096 | 2 | "\x01\x01\x00\x0a\x00\x00\x02\x00ab" |

### `tds_parse_header(hdr8: bytes) -> TdsHeader`
Parses an 8-byte MS-TDS packet header (`[type][status][len_be:2][spid_be:2][pkt_id][window]`),
failing closed (`ok == false`) when `len(hdr8) < 8` or `length < 8`.
- When `len(hdr8) < 8`, returns `not result.ok`

### `encode_prelogin(encrypt_mode: int, fedauth_req: bool) -> bytes`
Encodes an MS-TDS `PRELOGIN` payload advertising `VERSION`, `ENCRYPTION`, `INSTOPT`, `THREADID`,
`MARS = 0`, and optional `FEDAUTHREQUIRED = 1`.
- Returns `len(result) >= 39`

### `decode_prelogin_encrypt(payload: bytes) -> int`
Parses the `ENCRYPTION` option byte (`0..=3`) from a server `PRELOGIN` response payload, or
returns `-1` if malformed or absent.
- Returns `-1 <= result <= 255`

| payload | returns |
| --- | --- |
| "" | -1 |
| "\x01\x00\x06\x00\x01\xff\x01" | 1 |
| "\x01\x00\x06\x00\x01\xff\x00" | 0 |

### `encode_login7(host: bytes, database: bytes, username: bytes, password: bytes, app_name: bytes, fedauth_token: bytes) -> bytes`
Encodes an MS-TDS 7.4/8.0 `LOGIN7` payload with UTF-16LE fields, MS-TDS obfuscated password for
SQL Auth, and optional Microsoft Entra ID OAuth `FEDAUTH` Feature Extension (`FeatureId = 0x02`)
carrying `UTF-16LE(fedauth_token)`.
- Returns `len(result) >= 94`

### `encode_sql_batch(sql_utf8: bytes, txn_desc: int) -> bytes`
Encodes an MS-TDS `SQL_BATCH` (`0x01`) payload prefixed with `ALL_HEADERS` carrying `txn_desc`
followed by `UTF-16LE(sql_utf8)`.
- Returns `len(result) >= 22`

### `encode_rpc_sp_executesql(sql_utf8: bytes, params_tlv: bytes, txn_desc: int) -> bytes`
Encodes an MS-TDS `RPCRequest` (`0x03`) invoking `ProcID = 0x000A` (`sp_executesql`) with
`ALL_HEADERS`, UTF-16LE statement, auto-generated `@p1..@pN` parameter declarations, and typed
MS-TDS parameter payloads unpacked from `ext/sql/driver` `params_tlv`.
- Returns `len(result) >= 34`

### `decode_tds_tokens(stream: bytes) -> TdsTokenResult`
Decodes a reassembled MS-TDS tabular result token stream (`COLMETADATA`, `ROW`, `NBCROW`,
`DONE`/`DONEPROC`/`DONEINPROC`, `ERROR`, `INFO`, `LOGINACK`, `ENVCHANGE`, `RETURNSTATUS`,
`FEATUREEXTACK`) into `TdsTokenResult` and a flat `TSR1` resultset.
- When `len(stream) == 0`, returns `not result.ok`

### `tsr1_col_count(tsr1: bytes) -> int`
Returns the number of columns in a decoded `TSR1` resultset (`0` if invalid/empty).
- Returns `0 <= result <= 128`

| tsr1 | returns |
| --- | --- |
| "" | 0 |
| "TSR1\x01\x00\x00\x00\x00\x00\x00\x00\x14\x00\x00\x00\x02\x00\x00\x00id" | 1 |

### `tsr1_row_count(tsr1: bytes) -> int`
Returns the number of rows in a decoded `TSR1` resultset (`0` if invalid/empty).
- Returns `0 <= result <= 4096`

| tsr1 | returns |
| --- | --- |
| "" | 0 |
| "TSR1\x01\x00\x00\x00\x00\x00\x00\x00\x14\x00\x00\x00\x02\x00\x00\x00id" | 0 |

### `tsr1_col_name(tsr1: bytes, col_idx: int) -> bytes`
Returns the UTF-8 name of column `col_idx` in `tsr1`, or `""` if out of bounds.

| tsr1 | col_idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "TSR1\x01\x00\x00\x00\x00\x00\x00\x00\x14\x00\x00\x00\x02\x00\x00\x00id" | 0 | "id" |

### `tsr1_cell_is_null(tsr1: bytes, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` is SQL `NULL` or out of bounds.

| tsr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | true |
| "TSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | false |

### `tsr1_cell_text(tsr1: bytes, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 text representation of cell `(row_idx, col_idx)`, or `""` if `NULL` or out
of bounds.

| tsr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | "" |
| "TSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | "42" |

### `tsr1_cell_i64(tsr1: bytes, row_idx: int, col_idx: int) -> int`
Parses the signed 64-bit integer value of cell `(row_idx, col_idx)`, returning `0` if `NULL`,
non-numeric, or out of bounds.

| tsr1 | row_idx | col_idx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "TSR1\x01\x00\x00\x00\x01\x00\x00\x00\x1d\x00\x00\x00\x02\x00\x00\x00\x00\x1f\x00\x00\x00\x02\x00\x00\x00id42" | 0 | 0 | 42 |
