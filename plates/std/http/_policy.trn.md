# std/http

Capability ceiling for `std/http`: `alloc`, `async`, and `http` only (no filesystem, database, clock, RNG, or console I/O).

## Permissions
- Only: `alloc, async, http`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
