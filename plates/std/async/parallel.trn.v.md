# std/async/parallel

High-level, Z3-verified, lock-free work-stealing OS-thread parallel combinators (`clamp_workers`,
`parallel_for`, `parallel_map_i64`, `parallel_reduce_i64`).

Each worker thread claims indices via a 64-byte cache-line-padded `AtomicI64` work counter
(`std/async/atomic::atomic_fetch_add`), executes every item inside an isolated per-item
`(arena_scope ...)` for automatic heap reclamation on each thread's private bump arena, and
writes mapped results with release-ordered atomic stores before joining. The calling thread
participates as worker `0`, so `count <= 1` or `workers <= 1` spawns zero OS threads.

## Constants
- `MAX_PARALLEL_WORKERS = 64`
- `MAX_PARALLEL_ITEMS = 1048576`

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Guidance
- Use `parallel_for`, `parallel_map_i64`, or `parallel_reduce_i64` for multi-core CPU/compute loops (`alloc, async`) instead of manual `(host thread.spawn ...)` or round-robin sharding: atomic work-stealing prevents head-of-line blocking and per-item `arena_scope` prevents memory growth.
- For concurrent file/network/HTTP/clock tasks, use `ext/host/worker::parallel_for_io_auto` (auto-sized to host CPU cores).

## Behavior

### `clamp_workers(requested: int, count: int) -> int`

Clamps requested worker thread count into `[1, min(64, max(1, count))]`, returning `1` when
`count <= 1` or `requested <= 1`.

- Returns `1 <= result <= 64 and (count <= 1 implies result == 1) and (requested <= 1 implies result == 1)`

| requested | count | returns |
| --- | --- | --- |
| 0 | 10 | 1 |
| 8 | 0 | 1 |
| 8 | 1 | 1 |
| 8 | 4 | 4 |
| 4 | 100 | 4 |
| 128 | 100 | 64 |

### `parallel_for(count: int, workers: int, task: ParallelFn) -> int`

Executes `task(i)` for every `i` in `0 .. count` across `clamp_workers(workers, count)`
work-stealing OS threads (each item inside `(arena_scope ...)`). Returns the number of items for
which `task(i)` returned a negative value (`0` when all items succeed), or `-1` if `count < 0` or
`count > 1048576`.

- Returns `result >= -1 and ((count < 0 or count > 1048576) implies result == -1) and (count == 0 implies result == 0)`

### `parallel_map_i64(count: int, workers: int, out: buf, task: ParallelFn) -> int`

Evaluates `out[i] = task(i)` for every `i` in `0 .. count` across `clamp_workers(workers, count)`
work-stealing OS threads, writing results into `out[0 .. count]` after joining all workers.
Returns `count` on success, or `-1` if `count < 0`, `count > 1048576`, or `len(out) < count`.

- Returns `result >= -1 and ((count < 0 or count > 1048576 or len(out) < count) implies result == -1) and (count == 0 implies result == 0)`

### `parallel_reduce_i64(count: int, workers: int, init: int, map_fn: ParallelFn, reduce_fn: ReduceFn) -> int`

Evaluates `map_fn(i)` in parallel across `clamp_workers(workers, count)` work-stealing OS threads
and folds the mapped values deterministically left-to-right via `reduce_fn(acc, val)` starting
from `init`. Returns `init` when `count <= 0` or `count > 1048576`.

- Returns `(count <= 0 or count > 1048576) implies result == init`
