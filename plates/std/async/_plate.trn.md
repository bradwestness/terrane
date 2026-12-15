# std/async

Backpressured bounded async channels and WASI Preview 3 `stream<list<u8>>` primitives (`SimChan`) with Z3-verified capacity bounds, half-close draining, and deterministic retry backoff.

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
