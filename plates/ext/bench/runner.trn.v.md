# ext/bench/runner

Lightweight in-process microbenchmark timer and JSON reporter (`timer_start`, `timer_finish`,
`report_to_json`, `print_report_json`) built on `std/time/clock` and `ext/bench/stats`.

## Permissions
- Only: `alloc, clock, io`

## Dependencies
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `timer_start(name: bytes) -> BenchTimer`

Starts a monotonic nanosecond microbenchmark timer labeled `name` using `std/time/clock::mono_ns`.

### `timer_finish(t: BenchTimer, iters: int) -> BenchReport`

Stops timer `t`, computes elapsed nanoseconds & milliseconds, throughput (`ops_per_sec`), and
nanosecond latency (`ns_per_op`) for `iters` completed iterations, and returns a `BenchReport`.

### `report_to_json(r: BenchReport) -> bytes`

Formats `r` as a newline-terminated JSON line via `ext/bench/stats::format_micro_summary_json`.

- Returns `len(result) >= 2`

### `print_report_json(r: BenchReport) -> unit`

Writes `report_to_json(r)` to standard output.
