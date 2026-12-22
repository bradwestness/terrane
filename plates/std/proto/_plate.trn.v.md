# std/proto

Pure, zero-dependency, Z3-verified Protocol Buffers v3 wire format codec (`std/proto/wire`)
supporting LEB128 varints, ZigZag `sint32`/`sint64`, `fixed32`/`fixed64`, length-delimited
`string`/`bytes`/submessages, packed repeated fields, bounded nesting validation, and verbatim
unknown-field preservation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
