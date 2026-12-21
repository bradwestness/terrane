# std/alloc/tests/slab_reclamation_suite

Native test suite verifying OS-reclaimable `SlabPool` (all 8 power-of-two size classes `32..4096 B`,
O(1) free lists, generation-checked ABA/double-free rejection, `slab_trim`, `slab_pool_drop`),
reclaimable `VecI64` (`vec_new_heap` / `vec_drop`), reclaimable `HeapStrMap` (`heap_map_*`),
`heap_realloc_buf` / `heap_realloc_bytes`, and safe no-op free on bump-arena buffers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_slab_all_classes_and_aba() -> bool`

Exercises all 8 size classes, byte and `i64` read/write, generation-checked stale-handle rejection, free-list reuse, `slab_trim` on idle classes, and `slab_pool_drop`.

### `test_heap_vec_and_heap_map_reclaim() -> bool`

Grows a heap-backed `VecI64` and `HeapStrMap` across multiple OS-reclaimed doublings/rehashes, tests `heap_realloc_buf`/`heap_realloc_bytes`, and drops both cleanly.

### `test_arena_free_is_safe_noop() -> bool`

Verifies freeing a bump-arena `buf` or `bytes` slice via `heap_free_*` safely returns `false` without corrupting the arena.
