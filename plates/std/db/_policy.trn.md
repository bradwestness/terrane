# std/db

Capability ceiling for `std/db`: `alloc` and `db` only (no filesystem, HTTP, clock, RNG, async, or console I/O).

## Permissions
- Only: `alloc, db`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
