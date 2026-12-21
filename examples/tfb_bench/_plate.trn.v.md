# tfb_bench

Multi-core **TechEmpower Framework Benchmarks (TFB)** HTTP/1.1 server & native load generator built
100% in Terrane: `SO_REUSEPORT` OS worker-thread pool, non-blocking `poll()` connection
multiplexing, HTTP/1.1 keep-alive + pipelining with batched write coalescing, `SIGINT`/`SIGTERM`
graceful shutdown, 1 Hz cached RFC 7231 `Date` header, compile-time verified **Pave** `views/*.html`
templates for `/fortunes`, and embedded native-AOT **SQLite 3.55.0** (`ext/sqlite/db`) for
`/db`, `/queries`, `/fortunes`, and `/updates`.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/pave` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, io, net`)
- `ext/sqlite` (allow: `alloc, fs, io`)
- `ext/bench` (allow: `alloc, async, clock, fs, io, net`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked
