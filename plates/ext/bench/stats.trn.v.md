# ext/bench/stats

Pure-allocation (`Only: alloc`), Z3-verified benchmark latency histograms (64-bucket `0..63 ms`
legacy histogram and 128-bucket `0..66,000 us` log-linear microsecond histogram), `p50`/`p95`/`p99`
quantile extraction, throughput & `ns/op` math, and JSON / Markdown summary formatters.

## Constants
- `HIST_BUCKETS = 64`
- `HIST_US_BUCKETS = 128`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Overflow: checked

## Invariants
- `Histogram`: `len(counts) == 64`

## Behavior

### `hist_bucket(val_ms: int) -> int`

Clamps a millisecond sample `val_ms` into a valid histogram bucket index `0..=63`.

- Returns `0 <= result and result <= 63`

| val_ms | returns |
| --- | --- |
| -5 | 0 |
| 0 | 0 |
| 12 | 12 |
| 63 | 63 |
| 250 | 63 |

### `hist_us_bucket(val_us: int) -> int`

Maps a microsecond latency sample `val_us` into a 128-bucket log-linear histogram index
(`0..=63`: 10 us steps up to 630 us; `64..=95`: 100 us steps up to 3,800 us; `96..=127`: 2,000 us
steps up to 66,000 us).

- Returns `0 <= result and result <= 127`

| val_us | returns |
| --- | --- |
| -10 | 0 |
| 0 | 0 |
| 10 | 1 |
| 145 | 15 |
| 630 | 63 |
| 631 | 64 |
| 3800 | 95 |
| 3801 | 96 |
| 66000 | 127 |
| 999999 | 127 |

### `hist_us_bucket_val(bkt: int) -> int`

Returns the microsecond upper-bound latency (`0..=66000`) represented by bucket `bkt` (`0..=127`).

- Returns `0 <= result and result <= 66000`
- When `bkt >= 1`, returns `result >= 10`

| bkt | returns |
| --- | --- |
| -1 | 0 |
| 0 | 0 |
| 15 | 150 |
| 63 | 630 |
| 64 | 700 |
| 95 | 3800 |
| 96 | 4000 |
| 127 | 66000 |

### `hist_new() -> Histogram`

Allocates an empty 64-bucket `Histogram`.

### `hist_record(h: Histogram, val_ms: int) -> unit`

Records a single millisecond latency sample into `h`, clamping negative values to `0` and
values `> 63` into bucket `63`.

### `hist_percentile_from_buf(counts: buf, pct: int) -> int`

Computes the `pct`-th percentile (`1 <= pct <= 100`) bucket index (`0..=63`) from a 64-slot
histogram count buffer `counts`. Returns `0` when all buckets are zero.

- Given `len(counts) >= 64 and 1 <= pct <= 100`
- Returns `0 <= result and result <= 63`

### `hist_us_percentile_from_buf(counts: buf, pct: int) -> int`

Computes the `pct`-th percentile (`1 <= pct <= 100`) latency in microseconds (`0..=66000`) from a
128-slot microsecond histogram buffer `counts`. Returns `0` when all buckets are zero.

- Given `len(counts) >= 128 and 1 <= pct <= 100`
- Returns `0 <= result and result <= 66000`
- When `load(counts, 0) == 0 and load(counts, 1) > 0`, returns `result >= 10`

### `hist_percentile(h: Histogram, pct: int) -> int`

Computes the `pct`-th percentile (`1 <= pct <= 100`) bucket index (`0..=63`) from `h`.

- Given `1 <= pct <= 100`
- Returns `0 <= result and result <= 63`

### `ops_per_sec(count: int, elapsed_ms: int) -> int`

Computes integer operations per second (`count * 1000 / max(elapsed_ms, 1)`), clamping negative
counts to `0` and avoiding signed 64-bit overflow on large counts.

- Returns `result >= 0`

| count | elapsed_ms | returns |
| --- | --- | --- |
| 0 | 1000 | 0 |
| 5000 | 1000 | 5000 |
| 250 | 500 | 500 |
| -10 | 100 | 0 |

### `ns_per_op(elapsed_ms: int, count: int) -> int`

Computes integer nanoseconds per operation (`elapsed_ms * 1_000_000 / count`) for `count > 0`,
returning `0` when `count <= 0` or `elapsed_ms <= 0`.

- Returns `result >= 0`

| elapsed_ms | count | returns |
| --- | --- | --- |
| 100 | 100000 | 1000 |
| 10 | 0 | 0 |
| 0 | 500 | 0 |

### `summarize_hist(counts: buf, count: int, errors: int, bytes_total: int, elapsed_ms: int) -> Summary`

Builds a `Summary` record from a 64-bucket millisecond latency buffer `counts` and aggregate run
counters.

- Given `len(counts) >= 64`

### `summarize_hist_us(counts: buf, count: int, errors: int, bytes_total: int, elapsed_ms: int) -> Summary`

Builds a `Summary` record with microsecond (`p50_us`, `p95_us`, `p99_us`, `mean_us`, `min_us`,
`max_us`) and millisecond quantiles from a 128-bucket microsecond latency buffer `counts`.

- Given `len(counts) >= 128`
- Returns `result.ops_per_sec >= 0 and result.p50_us >= 0 and result.p50_us <= 66000 and result.p99_us >= 0 and result.p99_us <= 66000`

### `format_http_summary_json(path: bytes, threads: int, conns: int, pipeline: int, s: Summary) -> bytes`

Formats a benchmark `Summary` as a single newline-terminated JSON object including microsecond
(`p50_us`, `p95_us`, `p99_us`, `mean_us`) and millisecond quantiles.

- Returns `len(result) >= 2`

### `format_micro_summary_json(name: bytes, iters: int, elapsed_ms: int) -> bytes`

Formats an in-process microbenchmark result as a single newline-terminated JSON object with
`name`, `iters`, `elapsed_ms`, `ops_per_sec`, and `ns_per_op`.

- Returns `len(result) >= 2`

### `format_summary_md_row(name: bytes, s: Summary) -> bytes`

Formats a benchmark `Summary` as a Markdown table row (`| name | req/s | p50 | p95 | p99 | errors |\n`).

- Returns `len(result) >= 2`
