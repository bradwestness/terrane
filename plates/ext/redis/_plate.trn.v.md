# ext/redis

Native **RESP3 / RESP2** Redis client over dual-stack TCP and pure-Terrane TLS 1.3 (`ext/tls`),
supporting `HELLO 3` / `AUTH` / `SELECT`, core KV/hash/list/TTL commands, single-write request
pipelining, Pub/Sub subscriptions, bounded connection pooling (`RedisPool`), and atomic rate
limiting with zero external dependencies.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked
