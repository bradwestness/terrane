# ext/host/worker

In-process supervised background workers, periodic interval & cron job schedulers, structured
lock-free cancellation tokens (`CancelToken`), CAS-backed bounded concurrency gates
(`ConcurrencyLimit`), and graceful `SIGINT`/`SIGTERM` drain (`Supervisor`).

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/time` (allow: `alloc, clock`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Use `parallel_for_io_auto` (or `parallel_for_io`) for concurrent multi-core I/O, filesystem, network, or HTTP work: it uses lock-free atomic work-stealing across OS threads with per-item `arena_scope` reclamation and automatic host CPU detection (`cpu_count`).
- Use `supervisor_new` + `supervisor_spawn_worker` / `supervisor_run_supervised` / `supervisor_run_interval` / `supervisor_run_cron` for `SIGINT`/`SIGTERM`-aware background jobs with bounded restarts and graceful drain (`supervisor_drain`), and `concurrency_limit_new` + `with_concurrency_limit` to cap parallelism lock-free.

## Behavior

### `cpu_count() -> int`

Detects available container-aware CPU cores (`/proc/self/status` `Cpus_allowed_list:` capped by
`/sys/fs/cgroup/cpu.max`, falling back to `/sys/devices/system/cpu/online` on Linux and `4` on
other platforms) clamped to `1..=64`.

- Returns `1 <= result <= 64`

### `parallel_for_io(count: int, workers: int, task: IoTaskFn) -> int`

Executes full-effect I/O closure `task(i)` for `i` in `0 .. count` across
`clamp_workers(workers, count)` work-stealing OS threads (each item inside `(arena_scope ...)`).
Returns the number of items returning `< 0` (`0` when all succeed), or `-1` on invalid `count`.

- Returns `result >= -1 and ((count < 0 or count > 1048576) implies result == -1) and (count == 0 implies result == 0)`

### `parallel_for_io_auto(count: int, task: IoTaskFn) -> int`

Pit-of-success default wrapper around `parallel_for_io` that automatically sizes the OS-thread
work-stealing pool to `cpu_count()`.

- Returns `result >= -1 and ((count < 0 or count > 1048576) implies result == -1) and (count == 0 implies result == 0)`

### `supervisor_spawn_worker(sup: Supervisor, body: WorkerFn) -> int`

Spawns `supervisor_run_supervised(sup, body)` on a dedicated background OS thread via
`(host thread.spawn ...)` and returns its native thread handle (`> 0`) for joining via
`std/async/atomic::thread_join` after `supervisor_drain(sup)`.

- Unchecked: `spawns an OS thread running supervisor_run_supervised; covered by native worker integration tests`

### `cancel_token_new() -> CancelToken`

Allocates a lock-free `CancelToken` initialized in the uncancelled (`0`) state.

### `cancel_trigger(tok: CancelToken) -> unit`

Atomically marks `tok` as cancelled (`1`). Safe to call repeatedly from any thread or handler.

### `cancel_is_requested(tok: CancelToken) -> bool`

Returns `true` iff `cancel_trigger(tok)` has been invoked.

### `concurrency_limit_new(max_concurrent: int) -> ConcurrencyLimit`

Creates a CAS-backed bounded concurrency limiter clamped to `1..=10000`.

### `concurrency_try_acquire(lim: ConcurrencyLimit) -> bool`

Atomically acquires one concurrency slot if `in_flight < max_concurrent`, returning `false` if full.

### `concurrency_release(lim: ConcurrencyLimit) -> unit`

Atomically releases one acquired concurrency slot (clamped at `0`).

### `concurrency_in_flight(lim: ConcurrencyLimit) -> int`

Returns the current number of active slots held on `lim`.

### `with_concurrency_limit(lim: ConcurrencyLimit, tok: CancelToken, body: WorkerFn) -> int`

Acquires a slot on `lim` (returning `-2` if saturated or `-3` if `tok` is cancelled), invokes
`body(tok)`, and guarantees `concurrency_release(lim)` before returning `body`'s result.

### `supervisor_new(drain_timeout_ms: int, max_restarts: int, backoff_ms: int) -> Supervisor`

Creates a `Supervisor` owning a shared `CancelToken`, atomic worker/restart/run counters, and a
non-blocking OS `SIGINT`/`SIGTERM` signal descriptor (`std/http/serve::signal_fd()`).

### `supervisor_token(sup: Supervisor) -> CancelToken`

Returns `sup`'s shared `CancelToken`.

### `supervisor_poll_signal(sup: Supervisor) -> bool`

Non-blockingly checks for OS `SIGINT`/`SIGTERM`; if received, triggers `sup`'s `CancelToken` and
returns `true`.

### `supervisor_sleep_cancelable(sup: Supervisor, duration_ms: int) -> bool`

Sleeps up to `duration_ms` in short cancel-responsive `10 ms` slices, polling both `sup.cancel` and
OS `SIGINT`/`SIGTERM`. Returns `true` if the full duration elapsed, or `false` if cancelled early.

### `supervisor_run_supervised(sup: Supervisor, body: WorkerFn) -> int`

Executes worker closure `body(tok)` with automatic restart-on-failure (`result < 0`) and capped
exponential backoff up to `sup.max_restarts`, halting immediately on `result >= 0`, cancellation,
or `SIGTERM`.

### `supervisor_run_interval(sup: Supervisor, interval_ms: int, max_ticks: int, body: JobTickFn) -> int`

Runs periodic job closure `body(tok, tick_index)` every `interval_ms` milliseconds up to `max_ticks`
runs (`0` = run until cancelled / `SIGTERM`), returning the total completed ticks (`>= 0`).

### `supervisor_run_cron(sup: Supervisor, expr: ext/host/cron::CronExpr, max_runs: int, body: JobTickFn) -> int`

Schedules `body(tok, run_index)` on each matching UTC tick of `expr` via `cron::cron_next_after`,
sleeping cancelably between ticks and draining cleanly on cancellation or `SIGTERM`.

### `supervisor_restarts(sup: Supervisor) -> int`

Returns the total number of supervised worker restarts performed by `sup`.

### `supervisor_runs(sup: Supervisor) -> int`

Returns the total number of periodic/cron job ticks executed by `sup`.

### `supervisor_drain(sup: Supervisor) -> bool`

Triggers `sup`'s `CancelToken`, waits up to `drain_timeout_ms` for `active_workers == 0`, closes
`sig_fd`, and returns `true` iff all workers drained before the deadline.
