# std/async/atomic

Z3-verified hardware atomic primitives (`AtomicI64`, `atomic_new`, `atomic_load`,
`atomic_store`, `atomic_fetch_add`, `atomic_cas`, `atomic_fetch_max`,
`atomic_reserve_aligned`) and OS thread join helper (`thread_join`) backed by x86-64
`lock xadd` / `lock cmpxchg`, baseline ARMv8.0-A LL/SC `ldaxr` / `stlxr` (compatible with
Raspberry Pi 3 / Zero 2 W through Pi 5 and Apple Silicon), and native OS threads with
per-thread lock-free bump arenas.

Each `AtomicI64` cell is padded to 64 bytes (`8` words) to prevent L1 cache-line false
sharing across cores.

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Guidance
- Prefer `std/async/parallel` (`parallel_for`, `parallel_map_i64`, `parallel_reduce_i64`) for data-parallel CPU work and `ext/host/worker::parallel_for_io_auto` for concurrent I/O work instead of hand-rolling `(host thread.spawn ...)` loops.
- Use `std/async/atomic` (`AtomicI64`, `thread_join`) directly when coordinating custom long-lived worker threads; allocate shared atomic counters/stop flags once outside `(arena_scope ...)`.

## Behavior

### `atomic_new(init: int) -> AtomicI64`

Allocates a 64-byte cache-line-padded `AtomicI64` initialized to `init`.

### `atomic_load(a: AtomicI64) -> int`

Performs an acquire-ordered atomic load of `a`.

### `atomic_store(a: AtomicI64, val: int) -> unit`

Performs a sequentially-consistent atomic store of `val` into `a`.

### `atomic_fetch_add(a: AtomicI64, delta: int) -> int`

Atomically adds `delta` to `a` (`lock xadd` on x86-64; ARMv8.0 LL/SC `ldaxr`/`stlxr` on
ARM64) and returns the previous value.

### `atomic_cas(a: AtomicI64, expected: int, desired: int) -> bool`

Atomically compares `a` with `expected` and, if equal, replaces it with `desired`, returning
`true` iff the swap succeeded.

### `atomic_fetch_max(a: AtomicI64, val: int) -> int`

Lock-free CAS loop that atomically updates `a = max(a, val)` and returns the resulting
maximum (`>= val`), bounded to at most 1024 CAS retries.

### `atomic_reserve_aligned(a: AtomicI64, byte_len: int) -> int`

Lock-free offset reservation for pre-allocated 4 KB-aligned storage files: validates
`byte_len > 0 and byte_len % 4096 == 0`, atomically executes `atomic_fetch_add(a, byte_len)`,
and returns the exclusive claimed byte offset (`>= 0`), or `-1` on invalid arguments.

- Returns `result >= -1`

### `thread_join(handle: int) -> int`

Blocks until the OS thread created by `(host thread.spawn worker_fn arg)` completes, reclaims
its stack and private thread-local bump arena, and returns `worker_fn`'s `i64` return value
(or `-1` if `handle <= 0`).
