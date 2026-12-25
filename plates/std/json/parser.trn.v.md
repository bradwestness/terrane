# std/json/parser

RFC 8259 JSON validator, zero-allocation span navigator (`object_find_span`, `array_len`,
`array_get_span`), typed scalar & span-scoped extractors (`get_i64_or`, `get_bool_or`, `has_key`,
`get_raw_at`, `get_string_at`, `get_i64_at`, `array_raw_at`, `array_string_at`, `array_i64_at`), and
UTF-8 string unescaper (`unescape_string`, `get_string_or`) with a strict 64-level nesting cap.

## Constants
- `JSON_INVALID = 0`
- `JSON_NULL = 1`
- `JSON_BOOL = 2`
- `JSON_NUMBER = 3`
- `JSON_STRING = 4`
- `JSON_ARRAY = 5`
- `JSON_OBJECT = 6`
- `MAX_DEPTH = 64`

## Limits
- Wasm size: <= 12 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Zero-copy span-based JSON parser (`object_find_span`, `array_get_span`, `get_string_at`, `get_i64_at`, `get_bool_at`, `get_raw_at`). Escape-free strings return zero-copy `subslice_bytes` views — prefer `get_*_at` over copying sub-objects.

## Behavior

### `validate(src: bytes) -> bool`

Returns `true` iff `src` is a complete, RFC 8259-valid JSON document with nesting depth `<= 64` and no trailing non-whitespace bytes. Runs in pure zero-allocation `O(N)` time using a 64-bit nesting stack.

| src | returns |
| --- | --- |
| "null" | true |
| "true" | true |
| "false" | true |
| "0" | true |
| "-42" | true |
| "3.14e-2" | true |
| "\"hello\\n\\u0041\"" | true |
| "[1, true, null, {\"a\": \"b\"}]" | true |
| "{}" | true |
| "[]" | true |
| "" | false |
| "   " | false |
| "01" | false |
| "+1" | false |
| "1." | false |
| "[1,]" | false |
| "{\"a\":1,}" | false |
| "{\"a\" 1}" | false |
| "\"bad\\x\"" | false |
| "true false" | false |
| "1e+" | false |
| "[[[[[]]]]]" | true |

### `skip_value(src: bytes, start: int, end: int) -> int`

Scans a single RFC 8259 JSON value starting at `src[start..end)` (ignoring leading whitespace) and returns its exclusive end index, or `-1` if malformed or deeper than `MAX_DEPTH`.

- Given `0 <= start <= end <= len(src)`
- Returns `result == -1 or (start < result and result <= end)`

| src | start | end | returns |
| --- | --- | --- | --- |
| "  123 , 456" | 0 | 11 | 5 |
| "{\"k\":[1,2]}x" | 0 | 12 | 11 |
| "\"a\\\"b\"!" | 0 | 7 | 6 |
| "tru" | 0 | 3 | -1 |

### `value_kind(src: bytes, start: int, end: int) -> int`

Classifies the trimmed JSON value at `src[start..end)` as `JSON_NULL` (`1`), `JSON_BOOL` (`2`), `JSON_NUMBER` (`3`), `JSON_STRING` (`4`), `JSON_ARRAY` (`5`), `JSON_OBJECT` (`6`), or `JSON_INVALID` (`0`).

- Given `0 <= start <= end <= len(src)`
- Returns `0 <= result <= 6`

| src | start | end | returns |
| --- | --- | --- | --- |
| "null" | 0 | 4 | 1 |
| "false" | 0 | 5 | 2 |
| "-99" | 0 | 3 | 3 |
| "\"ok\"" | 0 | 4 | 4 |
| "[1,2]" | 0 | 5 | 5 |
| "{\"a\":1}" | 0 | 7 | 6 |
| "{bad}" | 0 | 5 | 0 |

### `object_find_span(src: bytes, start: int, end: int, key: bytes, out_span: buf) -> int`

Scans a JSON object `src[start..end)` for top-level member `key`, writing `[val_start, val_end]` into `out_span[0..2]` and returning `1` if found, `0` if valid object without `key`, or `-1` if malformed or not an object.

- Given `0 <= start <= end <= len(src) and len(out_span) >= 2`
- Returns `-1 <= result <= 1`

### `array_len(src: bytes, start: int, end: int) -> int`

Returns the number of elements in JSON array `src[start..end)`, or `-1` if malformed or not an array.

- Given `0 <= start <= end <= len(src)`
- Returns `result >= -1`

| src | start | end | returns |
| --- | --- | --- | --- |
| "[]" | 0 | 2 | 0 |
| "[10, 20, 30]" | 0 | 12 | 3 |
| "[{\"a\":[1,2]}, true]" | 0 | 19 | 2 |
| "[1,]" | 0 | 4 | -1 |
| "{}" | 0 | 2 | -1 |

### `array_get_span(src: bytes, start: int, end: int, index: int, out_span: buf) -> int`

Locates element `index` of JSON array `src[start..end)`, writing `[elem_start, elem_end]` into `out_span[0..2]` and returning `1` if found, `0` if `index` is out of range, or `-1` if malformed or not an array.

- Given `0 <= start <= end <= len(src) and len(out_span) >= 2`
- Returns `-1 <= result <= 1`

### `parse_bool_span(src: bytes, start: int, end: int) -> int`

Parses a JSON boolean at `src[start..end)`, returning `1` for `true`, `0` for `false`, or `-1` otherwise.

- Given `0 <= start <= end <= len(src)`
- Returns `-1 <= result <= 1`

| src | start | end | returns |
| --- | --- | --- | --- |
| " true " | 0 | 6 | 1 |
| "false" | 0 | 5 | 0 |
| "1" | 0 | 1 | -1 |

### `parse_i64_span(src: bytes, start: int, end: int, fallback: int) -> int`

Parses a strict RFC 8259 signed 64-bit integer at `src[start..end)` (rejecting leading `+`, leading zeros like `01`, decimals, and overflow), returning `fallback` on failure.

- Given `0 <= start <= end <= len(src)`

| src | start | end | fallback | returns |
| --- | --- | --- | --- | --- |
| " 42 " | 0 | 4 | -1 | 42 |
| "-9223372036854775808" | 0 | 20 | 0 | -9223372036854775808 |
| "0" | 0 | 1 | -1 | 0 |
| "01" | 0 | 2 | -1 | -1 |
| "+5" | 0 | 2 | -1 | -1 |
| "3.14" | 0 | 4 | -1 | -1 |

### `is_null_span(src: bytes, start: int, end: int) -> bool`

Returns `true` iff the trimmed slice `src[start..end)` is the literal `null`.

- Given `0 <= start <= end <= len(src)`

| src | start | end | returns |
| --- | --- | --- | --- |
| " null " | 0 | 6 | true |
| "false" | 0 | 5 | false |

### `unescape_string(src: bytes, start: int, end: int) -> bytes`

Unescapes a JSON string literal `src[start..end)` (supporting `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, `\uXXXX` BMP escapes, and UTF-16 surrogate pairs `\uD800..\uDBFF\uDC00..\uDFFF` encoded to UTF-8). Returns empty bytes if invalid.

- Given `0 <= start <= end <= len(src)`
- Returns `len(result) <= end - start`

| src | start | end | returns |
| --- | --- | --- | --- |
| "\"hello\"" | 0 | 7 | "hello" |
| "\"a\\nb\\tc\\\"d\\\\e\"" | 0 | 15 | "a\nb\tc\"d\\e" |
| "\"\\u0041\\u00e9\"" | 0 | 14 | "Aé" |
| "\"\\uD83D\\uDE00\"" | 0 | 14 | "😀" |
| "\"unterminated" | 0 | 13 | "" |

### `has_key(json: bytes, key: bytes) -> bool`

Returns `true` iff `json` is a valid JSON object containing top-level member `key`.

| json | key | returns |
| --- | --- | --- |
| "{\"id\":42,\"ok\":true}" | "id" | true |
| "{\"id\":42,\"ok\":true}" | "missing" | false |
| "{\"\\u0069d\":42}" | "id" | true |
| "[1,2]" | "id" | false |

### `get_i64_or(json: bytes, key: bytes, fallback: int) -> int`

Looks up top-level integer member `key` in JSON object `json`, returning `fallback` if absent or not a valid `i64`.

| json | key | fallback | returns |
| --- | --- | --- | --- |
| "{\"amount\":2500,\"ok\":true}" | "amount" | -1 | 2500 |
| "{\"amount\":2500,\"ok\":true}" | "missing" | -1 | -1 |
| "{\"amount\":1,\"amount\":2500}" | "amount" | -1 | 2500 |
| "{\"amount\":2500,}" | "amount" | -1 | -1 |
| "{\"amount\":\"2500\"}" | "amount" | -1 | -1 |

### `get_bool_or(json: bytes, key: bytes, fallback: bool) -> bool`

Looks up top-level boolean member `key` in JSON object `json`, returning `fallback` if absent or not a boolean.

| json | key | fallback | returns |
| --- | --- | --- | --- |
| "{\"paid\":true}" | "paid" | false | true |
| "{\"paid\":false}" | "paid" | true | false |
| "{}" | "paid" | true | true |

### `get_string_or(json: bytes, key: bytes, fallback: bytes) -> bytes`

Looks up top-level string member `key` in JSON object `json` and returns its unescaped UTF-8 value, or `fallback` if absent or not a valid string.

| json | key | fallback | returns |
| --- | --- | --- | --- |
| "{\"msg\":\"hi\\nthere\"}" | "msg" | "none" | "hi\nthere" |
| "{\"msg\":\"\"}" | "msg" | "none" | "" |
| "{\"msg\":\"\\uD83D\\uDE00\"}" | "msg" | "none" | "😀" |
| "{\"msg\":123}" | "msg" | "none" | "none" |
| "{}" | "msg" | "none" | "none" |

### `get_raw_at(src: bytes, start: int, end: int, key: bytes, fallback: bytes) -> bytes`

Looks up member `key` within JSON object slice `src[start..end)` and returns its trimmed raw JSON token bytes (useful for decimal numbers like `"35.0"` or nested sub-objects), or `fallback` if absent or invalid.

| src | start | end | key | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "{\"temp\":35.0,\"ok\":true}" | 0 | 23 | "temp" | "--" | "35.0" |
| "{\"temp\":35.0}" | 0 | 13 | "missing" | "--" | "--" |

### `get_string_at(src: bytes, start: int, end: int, key: bytes, fallback: bytes) -> bytes`

Looks up string member `key` within JSON object slice `src[start..end)` and returns its unescaped UTF-8 value, or `fallback` if absent or not a string.

| src | start | end | key | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "{\"city\":\"St. Paul\"}" | 0 | 19 | "city" | "" | "St. Paul" |
| "{\"city\":42}" | 0 | 11 | "city" | "n/a" | "n/a" |

### `get_i64_at(src: bytes, start: int, end: int, key: bytes, fallback: int) -> int`

Looks up integer member `key` within JSON object slice `src[start..end)`, returning `fallback` if absent or not a valid `i64`.

| src | start | end | key | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "{\"code\":71}" | 0 | 11 | "code" | -1 | 71 |
| "{\"code\":3.5}" | 0 | 12 | "code" | -1 | -1 |

### `get_bool_at(src: bytes, start: int, end: int, key: bytes, fallback: bool) -> bool`

Looks up boolean member `key` within JSON object slice `src[start..end)`, returning `fallback` if absent or not a boolean.

| src | start | end | key | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "{\"ok\":true}" | 0 | 11 | "ok" | false | true |
| "{\"ok\":false}" | 0 | 12 | "ok" | true | false |
| "{\"ok\":1}" | 0 | 8 | "ok" | true | true |

### `array_raw_at(src: bytes, start: int, end: int, index: int, fallback: bytes) -> bytes`

Returns the trimmed raw JSON value slice at element `index` of JSON array `src[start..end)`, or `fallback` if out of range or invalid.

| src | start | end | index | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "[42.8, 31.3]" | 0 | 12 | 1 | "--" | "31.3" |
| "[42.8]" | 0 | 6 | 5 | "--" | "--" |

### `array_string_at(src: bytes, start: int, end: int, index: int, fallback: bytes) -> bytes`

Returns the unescaped UTF-8 string at element `index` of JSON array `src[start..end)`, or `fallback` if out of range or not a string.

| src | start | end | index | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "[\"2026-12-20\",\"2026-12-21\"]" | 0 | 27 | 1 | "" | "2026-12-21" |
| "[1,2]" | 0 | 5 | 0 | "x" | "x" |

### `array_i64_at(src: bytes, start: int, end: int, index: int, fallback: int) -> int`

Returns the integer at element `index` of JSON array `src[start..end)`, or `fallback` if out of range or not a valid `i64`.

| src | start | end | index | fallback | returns |
| --- | --- | --- | --- | --- | --- |
| "[3, 61, 95]" | 0 | 11 | 2 | -1 | 95 |
| "[3]" | 0 | 3 | 4 | -1 | -1 |
