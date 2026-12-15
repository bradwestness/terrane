# std/async

Capability ceiling for `std/async`: `alloc` and `async` only (no filesystem, HTTP, database, sockets, clock, RNG, or console I/O).

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
