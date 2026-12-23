# ext/mongo

Pure-Terrane, Z3-verified MongoDB wire protocol client over dual-stack TCP (`std/net/tcp`)
and pure-Terrane TLS 1.3 (`ext/tls`). Implements BSON v1.1 document/array encoding, validation,
and querying (`ext/mongo/bson`), a Z3-verified CEL-to-BSON filter compiler preventing operator
and `$where` injection (`ext/mongo/cel`), `OP_MSG` (2013) & `OP_COMPRESSED` (2012) Zstd wire
framing (`ext/mongo/wire`), and a high-level SCRAM-SHA-256 authenticated CRUD client with
`mongo_find_cel` / `mongo_update_one_cel` / `mongo_delete_one_cel` (`ext/mongo/client`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/cel` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
