# ext/bench/http

Multi-threaded non-blocking HTTP/1.1 keep-alive & pipelining load generator (`http_bench_config`,
`count_http_responses`, `run_http_bench`, `run_http_bench_json`) built directly on `std/net/tcp`,
`std/http/serve`, `std/async/atomic`, `thread.spawn`, and `ext/bench/stats`.

## Permissions
- Only: `alloc, async, clock, fs, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/async` (allow: `alloc, async`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Multi-threaded HTTP/1.1 keep-alive/pipelining load generator (`http_bench_config`, `run_http_bench`); pair with `ext/bench/stats::format_http_summary_json` and `ext/bench/runner::timer_start`/`timer_finish` for structured JSON benchmark output.

## Behavior

### `http_bench_config(host: bytes, port: int, path: bytes, threads: int, conns: int, pipeline: int, duration_ms: int) -> HttpBenchConfig`

Constructs a validated `HttpBenchConfig` with `threads` clamped to `1..=32`, `conns` clamped to
`threads..=512`, `pipeline` clamped to `1..=32`, and `duration_ms` clamped to `200..=60000`.

### `count_http_responses(b: bytes, n: int, max_want: int) -> int`

Counts complete `HTTP/1.1 200` `Content-Length`-framed responses in `b[0..n)` up to `max_want`
(capped at `64`). Returns packed `(ok_count << 32) | consumed_bytes`, or `-1` on a non-200 status
or invalid bounds.

- Given `0 <= max_want <= 64`

### `run_http_bench(cfg: HttpBenchConfig) -> ext/bench/stats::Summary`

Spawns `cfg.threads` OS worker threads holding `cfg.conns` persistent non-blocking HTTP/1.1
keep-alive connections to `(cfg.host, cfg.port)`, sends `cfg.pipeline`-deep pipelined `GET`
batches for `cfg.duration_ms` milliseconds, records monotonic microsecond latency via
`std/time/clock::mono_ns`, counts every connection failure, unexpected mid-flight EOF, write
failure, and non-200 status as an error, and returns a structured `ext/bench/stats::Summary`.

### `run_http_bench_json(host: bytes, port: int, path: bytes, threads: int, conns: int, pipeline: int, duration_ms: int) -> int`

Runs `run_http_bench`, prints the structured JSON summary via
`ext/bench/stats::format_http_summary_json`, and returns `0` iff `requests > 0` and `errors == 0`.
