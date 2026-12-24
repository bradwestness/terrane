# ext/dynamodb

Pure-Terrane, Z3-verified Amazon DynamoDB HTTP(S) client (`ext/dynamodb/codec`,
`ext/dynamodb/client`) using AWS Signature Version 4 (`std/crypto/sigv4`, `DynamoDB_20120810.*`),
TLS 1.3 (`ext/http/client`), typed AttributeValue marshaling/flattening, and CEL item filtering
(`ext/cel/eval`).

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
