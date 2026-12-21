# tfb_bench/loadgen

Native multi-threaded HTTP/1.1 keep-alive and pipelining benchmark driver (`run_bench`) built
directly on `std/net/tcp`, `std/http/serve`, `std/async/atomic`, and `thread.spawn`.

## Permissions
- Only: `alloc, async, clock, fs, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/async` (allow: `alloc, async`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `run_bench(host: bytes, port: int, path: bytes, threads: int, conns: int, pipeline: int, duration_ms: int) -> int`

Spawns `threads` OS worker threads holding `conns` total persistent HTTP/1.1 keep-alive connections
to `(host, port)`, sends `pipeline`-deep pipelined `GET <path> HTTP/1.1` batches for `duration_ms`
milliseconds, validates every `HTTP/1.1 200` response, and prints a structured JSON summary line
containing completed requests, errors, elapsed ms, throughput (`req_per_sec`), and `p50`/`p95`/`p99`
batch latency in microseconds. Returns `0` on success or non-zero if errors occurred.
