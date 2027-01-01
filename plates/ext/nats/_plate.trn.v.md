# ext/nats

Pure-Terrane, zero-C-dependency, Z3-verified **NATS Core + Headers + JetStream** client over
dual-stack TCP and RFC 8446 TLS 1.3 (STARTTLS and TLS-first) with unified `ext/cel/eval` JSON
message filtering.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/json` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
