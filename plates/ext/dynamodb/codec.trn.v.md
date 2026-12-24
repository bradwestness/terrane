# ext/dynamodb/codec

Pure, Z3-verified DynamoDB AttributeValue JSON builders, item flattener (`{"S":...}`, `{"N":...}`,
`{"BOOL":...}`, `{"NULL":true}` -> plain RFC 8259 JSON), and CEL item-list filter (`ext/cel/eval`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `ddb_attr_s(val: bytes) -> bytes`
Encodes a DynamoDB string AttributeValue `{"S":"<escaped>"}`.

| val | returns |
| --- | --- |
| "ada" | "{\"S\":\"ada\"}" |
| "a\"b" | "{\"S\":\"a\\\"b\"}" |

### `ddb_attr_n(val: int) -> bytes`
Encodes a DynamoDB numeric AttributeValue `{"N":"<val>"}`.

| val | returns |
| --- | --- |
| 42 | "{\"N\":\"42\"}" |
| -7 | "{\"N\":\"-7\"}" |

### `ddb_attr_bool(val: bool) -> bytes`
Encodes a DynamoDB boolean AttributeValue `{"BOOL":true|false}`.

| val | returns |
| --- | --- |
| true | "{\"BOOL\":true}" |
| false | "{\"BOOL\":false}" |

### `ddb_flatten_item(item_json: bytes) -> bytes`
Flattens a DynamoDB AttributeValue JSON object (`{"pk":{"S":"u1"},"score":{"N":"42"},"ok":{"BOOL":true},"n":{"NULL":true}}`)
into a plain RFC 8259 JSON object (`{"pk":"u1","score":42,"ok":true,"n":null}`), returning `""`
if `item_json` is not a valid JSON object.

| item_json | returns |
| --- | --- |
| "{\"pk\":{\"S\":\"u1\"},\"score\":{\"N\":\"42\"},\"ok\":{\"BOOL\":true},\"n\":{\"NULL\":true}}" | "{\"pk\":\"u1\",\"score\":42,\"ok\":true,\"n\":null}" |
| "not-json" | "" |

### `ddb_filter_items_cel(resp_json: bytes, cel_expr: bytes) -> bytes`
Extracts `"Items"` from a DynamoDB `Scan` or `Query` JSON response, flattens each item via
`ddb_flatten_item`, filters items matching `cel_expr` via `ext/cel/eval::eval_json_bool`, and
returns `"\x00" + json_array` on success or `"\x01<reason>"` on invalid JSON or CEL error.
- Returns `len(result) >= 1`

| resp_json | cel_expr | returns |
| --- | --- | --- |
| "{\"Items\":[{\"id\":{\"S\":\"a\"},\"n\":{\"N\":\"10\"}},{\"id\":{\"S\":\"b\"},\"n\":{\"N\":\"25\"}}]}" | "n >= 20" | "\x00[{\"id\":\"b\",\"n\":25}]" |
| "bad" | "true" | "\x01invalid DynamoDB response JSON" |
| "{\"Items\":[{\"id\":{\"S\":\"a\"}}]}" | "1 +" | "\x01CEL filter evaluation failed" |
