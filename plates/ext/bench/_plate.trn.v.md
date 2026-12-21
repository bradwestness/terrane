# ext/bench

First-party, Z3-verified benchmarking library built strictly on `std/`:
- `ext/bench/stats` (`Only: alloc`) — 64-bucket latency histogram, `p50`/`p95`/`p99` quantiles,
  throughput & `ns/op` calculations, and structured JSON / Markdown summary formatters
- `ext/bench/runner` (`Only: alloc, clock, io`) — lightweight in-process microbenchmark timer and
  JSON reporter
- `ext/bench/http` (`Only: alloc, async, clock, fs, io, net`) — multi-threaded non-blocking
  HTTP/1.1 keep-alive & pipelining load generator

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
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
