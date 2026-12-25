# ext/otel/metrics

Lock-free atomic OpenTelemetry `AtomicCounter`, `AtomicGauge`, and explicit-bucket `AtomicHist`
(safe across multi-core `SO_REUSEPORT` worker pools) plus Prometheus / OpenMetrics text exposition
formatters (`ext/otel/metrics`).

## Constants
- `HIST_BOUND_COUNT = 10`
- `HIST_BUCKET_SLOTS = 11`

## Permissions
- Only: `alloc, async, io`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/io` (allow: `alloc, io`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Invariants
- `AtomicHist`: `len(bounds) == 10 and len(buckets) == 11`

## Guidance
- Allocate `AtomicCounter`, `AtomicGauge`, and `AtomicHist` ONCE at startup outside `(arena_scope ...)` and render Prometheus `/metrics` with `prom_push_*` + `prom_push_runtime_metrics` (or use `ext/pave/ops` on Pave apps).

## Behavior

### `counter_new(name: bytes, help: bytes) -> AtomicCounter`

Allocates a zero-initialized lock-free monotonic counter.

### `counter_add(c: AtomicCounter, delta: int) -> int`

Atomically increments `c` by `delta > 0` and returns the previous value (no-op when `delta <= 0`).

### `counter_get(c: AtomicCounter) -> int`

Atomically reads the current value of `c`.

### `gauge_new(name: bytes, help: bytes) -> AtomicGauge`

Allocates a zero-initialized lock-free gauge.

### `gauge_set(g: AtomicGauge, val_in: int) -> unit`

Atomically stores `val_in` into `g`.

### `gauge_add(g: AtomicGauge, delta: int) -> int`

Atomically adds signed `delta` to `g` and returns the previous value.

### `gauge_get(g: AtomicGauge) -> int`

Atomically reads the current value of `g`.

### `hist_default_ms(name: bytes, help: bytes) -> AtomicHist`

Allocates an explicit-bucket latency histogram with 10 canonical HTTP/DB millisecond boundaries
`[1, 5, 10, 25, 50, 100, 250, 500, 1000, 5000]` plus the `+Inf` overflow bucket.

### `hist_find_bucket(bounds: buf, val_ms: int) -> int`

Finds the first explicit bucket index (`0..=10`) whose upper bound `>= val_ms`, or `10` (`+Inf`).

- Given `len(bounds) >= 10`
- Returns `0 <= result and result <= 10`

### `hist_observe(h: AtomicHist, val_ms: int) -> unit`

Atomically records latency sample `val_ms` (clamped `>= 0`) into `h`'s matching bucket, `count`,
and `sum`.

### `hist_count(h: AtomicHist) -> int`

Atomically returns the total number of samples observed in `h`.

### `hist_sum(h: AtomicHist) -> int`

Atomically returns the sum of all samples observed in `h`.

### `prom_push_counter(out: std/alloc/str_buf::StrBuf, c: AtomicCounter) -> unit`

Appends `# HELP`, `# TYPE ... counter`, and the current value of `c` in Prometheus / OpenMetrics
text format.

### `prom_push_gauge(out: std/alloc/str_buf::StrBuf, g: AtomicGauge) -> unit`

Appends `# HELP`, `# TYPE ... gauge`, and the current value of `g` in Prometheus / OpenMetrics
text format.

### `prom_push_hist(out: std/alloc/str_buf::StrBuf, h: AtomicHist) -> unit`

Appends `# HELP`, `# TYPE ... histogram`, cumulative `_bucket{le="..."}` + `_bucket{le="+Inf"}`,
`_sum`, and `_count` lines in Prometheus / OpenMetrics text format.

### `prom_push_runtime_metrics(out: std/alloc/str_buf::StrBuf) -> unit`

Queries live process memory & descriptor telemetry via `std/io/sys::read_mem_stats` (`sys.mem_stats`)
and appends Prometheus gauge lines (`process_arena_used_bytes`, `process_arena_cap_bytes`,
`process_heap_live_bytes`, `process_heap_alloc_count`, `process_resident_memory_peak_bytes`,
and `process_open_fds`) to `out`.
