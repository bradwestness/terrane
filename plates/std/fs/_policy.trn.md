# std/fs

Capability ceiling for `std/fs`: `alloc` and `fs` only (no clock, RNG, async, or console I/O).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
