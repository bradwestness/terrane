# std/io/tests/sys_runtime_suite

Native test suite for `std/io/sys::read_mem_stats` (`sys.mem_stats`) verifying live OS-reclaimable
heap deltas (`mem.alloc_bytes`/`mem.free_bytes`), bump-arena tracking, and OS peak RSS.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/io` (allow: `alloc, io`)

## Limits
- Overflow: checked

## Tests

### `test_mem_stats_heap_and_arena() -> bool`

Verifies `read_mem_stats` reports valid arena capacity and OS peak RSS, increments
`heap_live_bytes` and `heap_alloc_count` on `mem.alloc_bytes`, and restores them on `mem.free_bytes`.
