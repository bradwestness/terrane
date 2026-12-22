# std/proto/tests/proto_suite

Native unit tests for `std/proto/wire` verifying LEB128 varints, ZigZag `sint32`/`sint64`,
`fixed32`/`fixed64`, length-delimited `string`/`bytes`/nested submessages, packed repeated fields,
unknown-field preservation, and malformed wire rejection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/proto` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_proto_scalars_and_zigzag() -> bool`

Verifies LEB128 varints, ZigZag `sint32`/`sint64`, `fixed32`/`fixed64`, `bool`, and `string` encoding/decoding.

### `test_proto_submsg_packed_and_unknown() -> bool`

Verifies nested length-delimited submessages, packed repeated varints, and verbatim unknown-field preservation.

### `test_proto_malformed_rejection() -> bool`

Verifies rejection of truncated varints, truncated length-delimited payloads, field number 0, deprecated groups, and overlong varints.
