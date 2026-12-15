# std/net

Capability ceiling for `std/net`: `alloc`, `async`, and `net` only (no filesystem, HTTP, database, clock, RNG, or console I/O).

## Permissions
- Only: `alloc, async, net`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
