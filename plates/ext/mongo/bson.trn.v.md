# ext/mongo/bson

Pure-Terrane, Z3-verified BSON v1.1 binary document and array encoder, bounded-depth validator,
and field/array inspector (`Only: alloc`).

## Constants
- `BSON_DOUBLE = 1`
- `BSON_STRING = 2`
- `BSON_DOC = 3`
- `BSON_ARRAY = 4`
- `BSON_BINARY = 5`
- `BSON_OID = 7`
- `BSON_BOOL = 8`
- `BSON_DATETIME = 9`
- `BSON_NULL = 10`
- `BSON_REGEX = 11`
- `BSON_INT32 = 16`
- `BSON_INT64 = 18`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `bson_put_str(body: bytes, key: bytes, val: bytes) -> bytes`
Appends a BSON UTF-8 string element (`0x02`) for `key` onto document body `body`.
- Returns `len(result) >= len(body)`

| body | key | val | returns |
| --- | --- | --- | --- |
| "" | "a" | "hi" | "\x02a\x00\x03\x00\x00\x00hi\x00" |

### `bson_put_i32(body: bytes, key: bytes, val: int) -> bytes`
Appends a BSON 32-bit signed integer element (`0x10`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | val | returns |
| --- | --- | --- | --- |
| "" | "n" | 1 | "\x10n\x00\x01\x00\x00\x00" |

### `bson_put_i64(body: bytes, key: bytes, val: int) -> bytes`
Appends a BSON 64-bit signed integer element (`0x12`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | val | returns |
| --- | --- | --- | --- |
| "" | "n" | 42 | "\x12n\x00\x2a\x00\x00\x00\x00\x00\x00\x00" |

### `bson_put_bool(body: bytes, key: bytes, val: bool) -> bytes`
Appends a BSON boolean element (`0x08`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | val | returns |
| --- | --- | --- | --- |
| "" | "ok" | true | "\x08ok\x00\x01" |

### `bson_put_null(body: bytes, key: bytes) -> bytes`
Appends a BSON null element (`0x0A`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | returns |
| --- | --- | --- |
| "" | "x" | "\x0ax\x00" |

### `bson_put_bin(body: bytes, key: bytes, subtype: int, data: bytes) -> bytes`
Appends a BSON binary element (`0x05`) with `subtype` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | subtype | data | returns |
| --- | --- | --- | --- | --- |
| "" | "b" | 0 | "xy" | "\x05b\x00\x02\x00\x00\x00\x00xy" |

### `bson_put_doc(body: bytes, key: bytes, doc_bytes: bytes) -> bytes`
Appends an embedded BSON document (`0x03`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | doc_bytes | returns |
| --- | --- | --- | --- |
| "" | "d" | "\x05\x00\x00\x00\x00" | "\x03d\x00\x05\x00\x00\x00\x00" |

### `bson_put_array(body: bytes, key: bytes, arr_doc: bytes) -> bytes`
Appends an embedded BSON array (`0x04`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | arr_doc | returns |
| --- | --- | --- | --- |
| "" | "a" | "\x05\x00\x00\x00\x00" | "\x04a\x00\x05\x00\x00\x00\x00" |

### `bson_put_regex(body: bytes, key: bytes, pattern: bytes, opts: bytes) -> bytes`
Appends a BSON regular expression (`0x0B`) for `key` onto `body`.
- Returns `len(result) >= len(body)`

| body | key | pattern | opts | returns |
| --- | --- | --- | --- | --- |
| "" | "r" | "^a" | "" | "\x0br\x00^a\x00\x00" |

### `bson_finish(body: bytes) -> bytes`
Finalizes document body `body` into a complete BSON document `[i32_le len+5][body][0x00]`.
- Returns `len(result) >= 5`

| body | returns |
| --- | --- |
| "" | "\x05\x00\x00\x00\x00" |
| "\x10n\x00\x01\x00\x00\x00" | "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x00" |

### `bson_index_key(idx: int) -> bytes`
Formats non-negative array index `idx` as its canonical BSON ASCII decimal key (`"0"`, `"1"`, ...).

| idx | returns |
| --- | --- |
| 0 | "0" |
| 12 | "12" |

### `bson_validate(doc: bytes) -> bool`
Validates a BSON v1.1 document header, trailing NUL byte, and nested element bounds (`depth <= 32`).

| doc | returns |
| --- | --- |
| "" | false |
| "\x05\x00\x00\x00\x00" | true |
| "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x00" | true |
| "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x01" | false |

### `bson_get_type(doc: bytes, key: bytes) -> int`
Returns the BSON element type byte (`1..=18`) for top-level `key`, or `0` if absent or invalid.
- Returns `0 <= result <= 255`

| doc | key | returns |
| --- | --- | --- |
| "" | "n" | 0 |
| "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x00" | "n" | 16 |
| "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x00" | "z" | 0 |

### `bson_get_str(doc: bytes, key: bytes) -> bytes`
Returns the UTF-8 string value of top-level `BSON_STRING` element `key`, or `""` if absent.

| doc | key | returns |
| --- | --- | --- |
| "" | "a" | "" |
| "\x0f\x00\x00\x00\x02a\x00\x03\x00\x00\x00hi\x00\x00" | "a" | "hi" |

### `bson_get_i64(doc: bytes, key: bytes) -> int`
Returns the signed 64-bit integer value of top-level `BSON_INT64`, `BSON_INT32`, `BSON_DATETIME`,
or `BSON_DOUBLE` (`1.0 -> 1`) element `key`, or `0` if absent.

| doc | key | returns |
| --- | --- | --- |
| "" | "n" | 0 |
| "\x0c\x00\x00\x00\x10n\x00\x01\x00\x00\x00\x00" | "n" | 1 |
| "\x10\x00\x00\x00\x12n\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x00" | "n" | 42 |

### `bson_get_ok(doc: bytes) -> bool`
Returns `true` iff top-level `"ok"` in `doc` is truthy (`1.0` double, non-zero `int32`/`int64`, or `true`).

| doc | returns |
| --- | --- |
| "" | false |
| "\x0d\x00\x00\x00\x10ok\x00\x01\x00\x00\x00\x00" | true |
| "\x11\x00\x00\x00\x01ok\x00\x00\x00\x00\x00\x00\x00\xf0\x3f\x00" | true |
| "\x11\x00\x00\x00\x01ok\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | false |

### `bson_get_bool(doc: bytes, key: bytes) -> bool`
Returns the boolean value of top-level `BSON_BOOL` element `key`, or `false` if absent.

| doc | key | returns |
| --- | --- | --- |
| "" | "b" | false |
| "\x0a\x00\x00\x00\x08ok\x00\x01\x00" | "ok" | true |

### `bson_get_bin(doc: bytes, key: bytes) -> bytes`
Returns the raw binary payload of top-level `BSON_BINARY` element `key`, or `""` if absent.

| doc | key | returns |
| --- | --- | --- |
| "" | "b" | "" |
| "\x0f\x00\x00\x00\x05b\x00\x02\x00\x00\x00\x00xy\x00" | "b" | "xy" |

### `bson_get_doc(doc: bytes, key: bytes) -> bytes`
Returns the embedded BSON document or array bytes of top-level `BSON_DOC`/`BSON_ARRAY` element
`key`, or `""` if absent.

| doc | key | returns |
| --- | --- | --- |
| "" | "d" | "" |
| "\x0d\x00\x00\x00\x03d\x00\x05\x00\x00\x00\x00\x00" | "d" | "\x05\x00\x00\x00\x00" |

### `bson_array_len(arr_doc: bytes) -> int`
Returns the number of top-level elements in BSON array document `arr_doc`, or `0` if invalid.
- Returns `result >= 0`

| arr_doc | returns |
| --- | --- |
| "" | 0 |
| "\x05\x00\x00\x00\x00" | 0 |
| "\x11\x00\x00\x00\x020\x00\x05\x00\x00\x00zstd\x00\x00" | 1 |

### `bson_array_doc_at(arr_doc: bytes, idx: int) -> bytes`
Returns the `idx`-th embedded BSON document inside `arr_doc`, or `""` if out of bounds.

| arr_doc | idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "\x0d\x00\x00\x00\x030\x00\x05\x00\x00\x00\x00\x00" | 0 | "\x05\x00\x00\x00\x00" |

### `bson_array_contains_str(arr_doc: bytes, needle: bytes) -> bool`
Returns `true` iff BSON array document `arr_doc` contains a `BSON_STRING` element equal to `needle`.

| arr_doc | needle | returns |
| --- | --- | --- |
| "" | "zstd" | false |
| "\x11\x00\x00\x00\x020\x00\x05\x00\x00\x00zstd\x00\x00" | "zstd" | true |
| "\x11\x00\x00\x00\x020\x00\x05\x00\x00\x00zstd\x00\x00" | "snappy" | false |
