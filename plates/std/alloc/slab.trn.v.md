# std/alloc/slab

Z3-verified, OS-reclaimable size-class slab pool (`SlabPool`) and arbitrary-size region heap
helpers (`heap_alloc_*` / `heap_free_*` / `heap_realloc_*`) backed by `mem.alloc_*` and
`mem.free_*` (`mmap`/`munmap` on Linux & macOS, `VirtualAlloc`/`VirtualFree` on Windows,
`calloc`/`free` on `--target llvm`, and inline Wasm linear memory in Wasm).

`SlabPool` provides 8 power-of-two size classes (`32 B`, `64 B`, `128 B`, `256 B`, `512 B`,
`1024 B`, `2048 B`, `4096 B`) with O(1) intrusive free lists, 24-bit per-slot generation counters
preventing double-free and stale-handle ABA bugs, automatic OS page reclamation when a size class
grows or drains to zero live slots, and explicit `slab_trim` / `slab_pool_drop`.

## Constants
- `SLAB_MAX_SIZE = 4096`
- `SLAB_NUM_CLASSES = 8`

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 500,000
- Overflow: checked

## Invariants
- `SlabPool`: `len(cls_cap) == 8 and len(cls_bump) == 8 and len(cls_live) == 8 and len(cls_head) == 8 and total_live >= 0 and total_live_bytes >= 0 and total_mapped_bytes >= 0`

## Behavior

### `slab_class_for_size(size: int) -> int`

Maps a requested allocation size `size` (`1..=4096`) to its power-of-two size class index (`0..=7`), or `-1` if out of range.

- Returns `-1 <= result <= 7`

| size | returns |
| --- | --- |
| 0 | -1 |
| 1 | 0 |
| 32 | 0 |
| 33 | 1 |
| 64 | 1 |
| 65 | 2 |
| 256 | 3 |
| 1024 | 5 |
| 4096 | 7 |
| 4097 | -1 |

### `slab_class_bytes(cls: int) -> int`

Returns the slot byte size (`32 << cls`) for size class `cls` (`0..=7`).

- Given `0 <= cls <= 7`
- Returns `32 <= result <= 4096`

| cls | returns |
| --- | --- |
| 0 | 32 |
| 1 | 64 |
| 3 | 256 |
| 7 | 4096 |

### `heap_alloc_buf(n: int) -> buf`

Allocates a zeroed, OS-page-backed `buf` of `n` 64-bit words via `mem.alloc_buf`.

- Given `0 <= n <= 8388608`
- Returns `len(result) == n`

### `heap_free_buf(b: buf) -> bool`

Consumes and releases an owned OS-page-backed `buf` (`mv`) via `mem.free_buf`, returning `true` if OS pages were reclaimed.

### `heap_alloc_bytes(n: int) -> bytes`

Allocates a zeroed, OS-page-backed `bytes` buffer of `n` bytes via `mem.alloc_bytes`.

- Given `0 <= n <= 67108864`
- Returns `len(result) == n`

### `heap_free_bytes(b: bytes) -> bool`

Consumes and releases an owned OS-page-backed `bytes` buffer (`mv`) via `mem.free_bytes`, returning `true` if OS pages were reclaimed.

### `heap_realloc_buf(old: buf, copy_len: int, new_cap: int) -> buf`

Allocates a new OS-page-backed `buf` of `new_cap` words, copies `copy_len` words from `old`, and consumes/frees `old` (`mv`) via `mem.free_buf`.

- Given `0 <= copy_len <= len(old) and copy_len <= new_cap <= 8388608`
- Returns `len(result) == new_cap`

### `heap_realloc_bytes(old: bytes, copy_len: int, new_cap: int) -> bytes`

Allocates a new OS-page-backed `bytes` buffer of `new_cap` bytes, copies `copy_len` bytes from `old`, and consumes/frees `old` (`mv`) via `mem.free_bytes`.

- Given `0 <= copy_len <= len(old) and copy_len <= new_cap <= 67108864`
- Returns `len(result) == new_cap`

### `slab_pool_new() -> SlabPool`

Creates an empty `SlabPool` with zero pre-mapped OS slabs.

- Returns `result.total_live == 0 and result.total_live_bytes == 0 and result.total_mapped_bytes == 0`

### `slab_alloc(p: SlabPool, size: int) -> int`

Allocates a slot from the size class covering `size` (`1..=4096`), returning a non-zero generation-tagged handle `(gen << 32) | (cls << 24) | slot_idx`, or `0` if `size` is invalid or capacity is exhausted.

- Returns `result >= 0`

### `slab_is_valid(p: SlabPool, handle: int) -> bool`

Returns `true` iff `handle` currently points to a live slot matching its stored generation counter.

### `slab_free(p: SlabPool, handle: int) -> bool`

Validates `handle`, increments the slot's generation counter to invalidate stale references, returns the slot to its O(1) free list, and returns `true` (or `false` on invalid/double-free).

### `slab_write(p: SlabPool, handle: int, off: int, src: bytes) -> bool`

Writes `src` at byte offset `off` inside the live slot identified by `handle` after checking generation and slot bounds.

### `slab_read(p: SlabPool, handle: int, off: int, length: int) -> bytes`

Reads `length` bytes from byte offset `off` inside the live slot identified by `handle` (returning empty `bytes` on invalid/stale handle or out-of-bounds range).

### `slab_write_i64(p: SlabPool, handle: int, word_idx: int, val_in: int) -> bool`

Writes a little-endian 64-bit integer `val_in` at 8-byte word index `word_idx` inside the live slot identified by `handle`.

### `slab_read_i64(p: SlabPool, handle: int, word_idx: int, default_val: int) -> int`

Reads a little-endian 64-bit integer from 8-byte word index `word_idx` inside the live slot identified by `handle`, or returns `default_val` if invalid/out of range.

### `slab_trim(p: SlabPool) -> int`

Unmaps every size class whose live slot count is `0` via `mem.free_bytes`/`mem.free_buf`, returning the total number of bytes reclaimed to the OS.

- Returns `result >= 0`

### `slab_pool_drop(p: SlabPool) -> int`

Unmaps all size-class slabs and metadata buffers in `p` via `mem.free_bytes`/`mem.free_buf`, resetting `p` to empty and returning total reclaimed bytes.

- Returns `result >= 0 and p.total_live == 0 and p.total_mapped_bytes == 0`

### `slab_live_slots(p: SlabPool) -> int`

Returns the current count of live allocated slots across all size classes.

- Returns `result >= 0`

### `slab_live_bytes(p: SlabPool) -> int`

Returns the current total byte footprint of live allocated slots across all size classes.

- Returns `result >= 0`

### `slab_mapped_bytes(p: SlabPool) -> int`

Returns the current total backing byte capacity mapped across all active size classes.

- Returns `result >= 0`

### `slab_roundtrip_demo(n: int) -> int`

Allocates `n` 64-byte slots, writes `i * 7` to each, verifies stale-handle rejection after freeing half, reuses freed slots via the O(1) free list, trims/drops the pool, and returns the verified checksum.

- Given `0 <= n <= 64`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 4 | 42 |
| 16 | 840 |
