# cli/gen/ir

Canonical `BDY1` Boundary IR binary TLV builder, validator, reader, and BLAKE3 content hasher
shared across all `terrane gen` flavor spokes (`db`, `openapi`, `proto`, `graphql`, `schema`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `TAG_META = 1`
- `TAG_RECORD = 2`
- `TAG_ENUM = 3`
- `TAG_OP = 4`
- `TY_INT = 1`
- `TY_BOOL = 2`
- `TY_BYTES = 3`
- `TY_F64 = 4`
- `FL_NULLABLE = 1`
- `FL_PRIMARY_KEY = 2`
- `FL_NON_EMPTY = 4`
- `FL_HAS_RANGE = 8`
- `FL_HAS_MAX_LEN = 16`
- `FL_REPEATED = 32`
- `OP_READ = 1`
- `OP_WRITE = 2`
- `OP_GET = 3`
- `OP_POST = 4`
- `OP_PUT = 5`
- `OP_PATCH = 6`
- `OP_DELETE = 7`
- `OP_RPC = 8`
- `OP_GQL_QUERY = 9`
- `OP_GQL_MUTATION = 10`
- `RET_ONE = 1`
- `RET_OPT = 2`
- `RET_MANY = 3`
- `RET_SCALAR = 4`
- `RET_EXEC = 5`
- `PSRC_SQL = 1`
- `PSRC_PATH = 2`
- `PSRC_QUERY = 3`
- `PSRC_BODY = 4`
- `PSRC_HEADER = 5`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `ir_new(plate_name: bytes, flavor: bytes, target: bytes, source_hash: bytes) -> bytes`
Creates a canonical `BDY1` Boundary IR buffer containing the header and `TAG_META` record.
- Returns `len(result) >= 25`

| plate_name | flavor | target | source_hash | returns |
| --- | --- | --- | --- | --- |
| "users_db" | "db" | "sqlite" | "abc" | "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" |

### `ir_validate(ir: bytes) -> bool`
Validates `BDY1` magic, framing bounds, and presence of a well-formed `TAG_META` record.

| ir | returns |
| --- | --- |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | true |
| "BAD0" | false |
| "" | false |

### `ir_hash_hex(ir: bytes) -> bytes`
Computes the canonical 64-byte lowercase hexadecimal BLAKE3 digest of `ir`.
- Returns `len(result) == 64`

### `ir_record_count(ir: bytes) -> int`
Counts `TAG_RECORD` entries in a valid `BDY1` Boundary IR buffer.
- Returns `result >= 0`

| ir | returns |
| --- | --- |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | 0 |
| "BDY1\x02\x00\x00\x00\x00" | 1 |
| "" | 0 |

### `ir_op_count(ir: bytes) -> int`
Counts `TAG_OP` entries in a valid `BDY1` Boundary IR buffer.
- Returns `result >= 0`

| ir | returns |
| --- | --- |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | 0 |
| "BDY1\x04\x00\x00\x00\x00" | 1 |
| "" | 0 |

### `ir_meta_field(ir: bytes, idx: int) -> bytes`
Reads metadata string `idx` (`0` = `plate_name`, `1` = `flavor`, `2` = `target`, `3` = `source_hash`).

| ir | idx | returns |
| --- | --- | --- |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | 0 | "users_db" |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | 1 | "db" |
| "BDY1\x01\x23\x00\x00\x00\x08\x00\x00\x00users_db\x02\x00\x00\x00db\x06\x00\x00\x00sqlite\x03\x00\x00\x00abc" | 2 | "sqlite" |

### `encode_field(name: bytes, type_kind: int, flags: int, min_val: int, max_val: int, max_len: int, field_num: int, wire_name: bytes) -> bytes`
Encodes one canonical Boundary IR record field payload.
- Returns `len(result) >= 34`

### `ir_append_record(ir: bytes, name: bytes, table_or_wire: bytes, field_cnt: int, fields_blob: bytes) -> bytes`
Appends a `TAG_RECORD` entry with `field_cnt` pre-encoded fields onto `ir`.
- Returns `len(result) >= len(ir)`

### `encode_param(name: bytes, type_kind: int, param_src: int, flags: int, min_val: int, max_val: int, max_len: int) -> bytes`
Encodes one canonical Boundary IR operation parameter payload.
- Returns `len(result) >= 27`

### `ir_append_op(ir: bytes, name: bytes, op_kind: int, ret_mode: int, ret_type: bytes, route_or_sql: bytes, param_cnt: int, params_blob: bytes) -> bytes`
Appends a `TAG_OP` entry with `param_cnt` pre-encoded parameters onto `ir`.
- Returns `len(result) >= len(ir)`

### `is_valid_ident(s: bytes) -> bool`
Returns `true` iff `s` is a safe ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`, `1..=64` bytes).

| s | returns |
| --- | --- |
| "UserRow" | true |
| "find_user_1" | true |
| "1bad" | false |
| "bad-name" | false |
| "" | false |

### `rd_u16(b: bytes, off: int) -> int`
Reads a little-endian unsigned 16-bit integer from `b` at `off`.
- Given `off >= 0 and len(b) >= 2 and off <= len(b) - 2`
- Returns `0 <= result <= 65535`

| b | off | returns |
| --- | --- | --- |
| "\x05\x01" | 0 | 261 |

### `rd_u32(b: bytes, off: int) -> int`
Reads a little-endian unsigned 32-bit integer from `b` at `off`.
- Given `off >= 0 and len(b) >= 4 and off <= len(b) - 4`
- Returns `0 <= result <= 4294967295`

| b | off | returns |
| --- | --- | --- |
| "\x02\x01\x00\x00" | 0 | 258 |

### `rd_i64(b: bytes, off: int) -> int`
Reads a little-endian 64-bit integer from `b` at `off`.
- Given `off >= 0 and len(b) >= 8 and off <= len(b) - 8`

| b | off | returns |
| --- | --- | --- |
| "\x2a\x00\x00\x00\x00\x00\x00\x00" | 0 | 42 |

### `push_str(out: std/alloc/str_buf::StrBuf, s: bytes) -> unit`
Appends `[u32_le len(s)][s]` onto `out`.
- Given `out.count >= 0 and out.count <= len(out.data)`
- Returns `out.count >= 0 and out.count <= len(out.data)`

### `skip_str(b: bytes, pos: int, end: int) -> int`
Skips one length-prefixed string starting at `pos` within `b[0..end]`, returning the next offset or `-1`.
- Given `pos >= 0 and pos <= end and end <= len(b)`
- Returns `-1 <= result <= end`

| b | pos | end | returns |
| --- | --- | --- | --- |
| "\x02\x00\x00\x00hi" | 0 | 6 | 6 |

### `read_str_at(b: bytes, pos: int, end: int) -> bytes`
Reads one length-prefixed string starting at `pos` within `b[0..end]`, or `""` if truncated.
- Given `pos >= 0 and pos <= end and end <= len(b)`

| b | pos | end | returns |
| --- | --- | --- | --- |
| "\x02\x00\x00\x00hi" | 0 | 6 | "hi" |
