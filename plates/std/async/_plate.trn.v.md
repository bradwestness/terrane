# std/async

Deterministic, DST-compatible cooperative async concurrency & synchronization primitives:
bounded `SimChan` streams (`stream`), latest-value broadcast (`watch`), single-use `oneshot`,
bounded SPSC `ring_buf`, write-once `once` cell, counting `semaphore`, Z3-guarded
cooperative `mutex` / `rwlock`, and native hardware atomics / OS thread helpers (`atomic`).

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked
