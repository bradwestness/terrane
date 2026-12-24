# ext/qdrant

Pure-Terrane, Z3-verified Qdrant REST vector database client (`ext/qdrant/cel`, `ext/qdrant/client`)
with a pure CEL-to-Qdrant Payload Filter compiler (`must`, `should`, `must_not`, `match`, `range`,
`any`, `text`), API-key auth, and TLS 1.3 via `ext/http/client`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
