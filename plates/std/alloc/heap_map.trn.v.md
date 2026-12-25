# std/alloc/heap_map

OS-reclaimable, collision-safe byte-slice / string-keyed open-addressed hash map (`HeapStrMap`)
backed by `mem.alloc_buf` / `mem.alloc_bytes` and `mem.free_buf` / `mem.free_bytes`.

Every rehash and key-arena growth automatically frees all superseded OS-backed tables via
`mem.free_buf` / `mem.free_bytes`, and `heap_map_drop` reclaims 100% of backing storage to the OS
(`munmap` / `VirtualFree` / `free`), eliminating monotonic arena growth for long-lived caches,
HTTP/2 stream tables, and session registries.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 10 KB
- Fuel: <= 400,000
- Overflow: bv

## Invariants
- `HeapStrMap`: `cap > 0 and len(offs) >= cap and len(lens) >= cap and len(hashes) >= cap and len(vals) >= cap and len(states) >= cap and 0 <= arena_len <= len(arena)`

## Guidance
- OS-heap-backed string map safe across `(arena_scope ...)` boundaries; always free when permanently done.

## Behavior

### `heap_map_new(min_cap: int) -> HeapStrMap`

Allocates an empty OS-heap-backed `HeapStrMap` with power-of-two slot capacity >= `min_cap` (minimum 8).

- Given `0 <= min_cap <= 4096`

### `heap_map_insert(m: HeapStrMap, key: bytes, val_in: int) -> bool`

Inserts or updates `(key, val_in)` in `m` (growing the OS-backed key arena and rehashing at >= 50% load while freeing superseded tables via `mem.free_*`), returning `true` if a new key was inserted.

### `heap_map_get_or(m: HeapStrMap, key: bytes, default_val: int) -> int`

Looks up `key` in `m` using FNV-1a hash + exact byte-slice comparison, returning its stored value or `default_val` if absent.

### `heap_map_contains(m: HeapStrMap, key: bytes) -> bool`

Returns `true` if `key` is currently present in `m`.

### `heap_map_remove(m: HeapStrMap, key: bytes) -> bool`

Removes `key` from `m` via tombstone marker and returns `true` if present.

### `heap_map_len(m: HeapStrMap) -> int`

Returns the current number of live entries in `m`.

- Returns `result >= 0`

### `heap_map_drop(m: HeapStrMap) -> int`

Frees all 6 OS-backed buffers (`arena`, `offs`, `lens`, `hashes`, `vals`, `states`) via `mem.free_*` and resets `m` to a minimal valid empty state, returning the number of buffers reclaimed (`0..=6`).

- Returns `0 <= result <= 6`

### `heap_map_roundtrip_demo(n: int) -> int`

Inserts `n` distinct keys (triggering OS-reclaimed rehashes), deletes half, checks lookups, drops the map, and returns the verified sum.

- Given `0 <= n <= 64`

| n | returns |
| --- | --- |
| 0 | 0 |
| 4 | 60 |
| 16 | 1200 |
