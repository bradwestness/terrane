# ext/redis/tests/redis_suite

Native unit tests for `ext/redis/resp` covering RESP2/RESP3 command encoding, streaming frame
decoding (simple, error, integer, bulk, null, boolean, double, array, map, push), incomplete frame
handling, and indexed array/map/push extraction.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/redis` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_resp3_encode_decode() -> bool`

Verifies RESP2/RESP3 encoding (`encode_cmd1`..`encode_cmd_packed`), all primitive & aggregate frame
decoders, incomplete stream handling, and `array_item` extraction on arrays, maps, and push frames.
