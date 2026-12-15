# std/sim

Capability ceiling for `std/sim`: arena allocation and deterministic PRNG only (zero I/O, zero wall clock).

## Permissions
- Only: `alloc, rng`

## Limits
- Wasm size: <= 6 KB
- Memory: <= 256 KB
- Fuel: <= 120,000
- Overflow: checked
