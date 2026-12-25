# std/json/builder

Comma-aware, RFC 8259-compliant structured JSON serializer (`JsonBuilder`). Eliminates manual
comma bookkeeping and string escaping in HTTP API handlers and protocol serializers.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 10 KB
- Fuel: <= 100,000
- Overflow: checked

## Invariants
- `JsonBuilder`: `0 <= count <= len(data) and 0 <= need_comma <= 1 and 0 <= depth <= 64`

## Guidance
- Comma-aware RFC 8259 JSON serializer. In `ext/http/app` handlers, call `ext/http/app::res_jb(res)` (which reuses the worker's buffer via `json_reset`) and use slice-native `json_str_slice` / `json_field_str_slice` / `json_as_bytes` to emit JSON with zero per-request allocations.

## Behavior

### `json_new(cap: int) -> JsonBuilder`

Allocates an empty `JsonBuilder` with initial byte capacity `cap`.

- Given `0 <= cap <= 65536`
- Returns `result.count == 0 and result.need_comma == 0 and result.depth == 0`

### `json_reset(b: JsonBuilder) -> unit`

Resets `b` (`count = 0`, `need_comma = 0`, `depth = 0`) while keeping its allocated backing buffer for zero-allocation reuse across requests.

- Returns `b.count == 0 and b.need_comma == 0 and b.depth == 0 and len(b.data) == old(len(b.data))`

### `json_begin_object(b: JsonBuilder) -> unit`

Starts a JSON object (`{`), automatically emitting a leading comma if required by an enclosing array.

- Returns `b.count >= 1 and b.count >= old(b.count) and b.need_comma == 0 and b.depth == if old(b.depth) < 64 { old(b.depth) + 1 } else { 64 }`

### `json_end_object(b: JsonBuilder) -> unit`

Closes the current JSON object (`}`) and marks `need_comma = 1` for subsequent siblings.

- Returns `b.count >= 1 and b.count >= old(b.count) and b.need_comma == 1 and b.depth == if old(b.depth) > 0 { old(b.depth) - 1 } else { 0 }`

### `json_begin_array(b: JsonBuilder) -> unit`

Starts a JSON array (`[`), automatically emitting a leading comma if required by an enclosing array.

- Returns `b.count >= 1 and b.count >= old(b.count) and b.need_comma == 0 and b.depth == if old(b.depth) < 64 { old(b.depth) + 1 } else { 64 }`

### `json_end_array(b: JsonBuilder) -> unit`

Closes the current JSON array (`]`) and marks `need_comma = 1` for subsequent siblings.

- Returns `b.count >= 1 and b.count >= old(b.count) and b.need_comma == 1 and b.depth == if old(b.depth) > 0 { old(b.depth) - 1 } else { 0 }`

### `json_key(b: JsonBuilder, key: bytes) -> unit`

Emits an object member key (`"key":`, RFC 8259 escaped), inserting a leading comma when needed and clearing `need_comma` for the immediately following value.

- Returns `b.count >= 1 and b.count >= old(b.count) and b.need_comma == 0 and b.depth == old(b.depth)`

### `json_null(b: JsonBuilder) -> unit`

Emits `null` (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_bool(b: JsonBuilder, v: bool) -> unit`

Emits `true` or `false` (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_i64(b: JsonBuilder, v: int) -> unit`

Emits a signed 64-bit decimal integer (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_str(b: JsonBuilder, s: bytes) -> unit`

Emits an RFC 8259 escaped JSON string literal (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_str_slice(b: JsonBuilder, s: bytes, start: int, length: int) -> unit`

Zero-copy slice variant of `json_str` emitting `s[start..start+length)` as an RFC 8259 escaped JSON string literal without allocating an intermediate `bytes` slice.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_raw(b: JsonBuilder, raw: bytes) -> unit`

Emits a pre-serialized raw JSON value slice (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_raw_slice(b: JsonBuilder, raw: bytes, start: int, length: int) -> unit`

Zero-copy slice variant of `json_raw` emitting `raw[start..start+length)` directly (with automatic comma handling).

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_field_str(b: JsonBuilder, key: bytes, val: bytes) -> unit`

Emits `"key":"<escaped val>"` in an object.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_field_str_slice(b: JsonBuilder, key: bytes, val: bytes, start: int, length: int) -> unit`

Zero-copy slice variant of `json_field_str` emitting `"key":"<escaped val[start..start+length)>"` in an object without copying the value slice.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_field_i64(b: JsonBuilder, key: bytes, val: int) -> unit`

Emits `"key":<val>` in an object.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_field_bool(b: JsonBuilder, key: bytes, val: bool) -> unit`

Emits `"key":true` or `"key":false` in an object.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_field_null(b: JsonBuilder, key: bytes) -> unit`

Emits `"key":null` in an object.

- Returns `b.count >= old(b.count) and b.need_comma == 1 and b.depth == old(b.depth)`

### `json_finish(b: JsonBuilder) -> bytes`

Returns the tightly sized serialized JSON byte slice accumulated in `b`.

- Returns `len(result) == b.count`

### `json_as_bytes(b: JsonBuilder) -> bytes`

Returns a zero-copy `bytes` view over the written JSON prefix `b.data[0..b.count]`.

- Returns `len(result) == b.count`
