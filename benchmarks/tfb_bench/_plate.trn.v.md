# tfb_bench

Multi-core **TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmark** server & native load
generator built 100% in Terrane: multi-worker OS thread pool, non-blocking `epoll`/`kqueue`/opt-in
Linux `io_uring` (PBUF ring + multishot recv + direct fixed files), HTTP/1.1 keep-alive + pipelining
with batched write coalescing, `SIGINT`/`SIGTERM` graceful shutdown, 1 Hz cached RFC 7231 `Date`
header, compile-time verified **Pave** `views/*.html` templates for `/fortunes`, and in-process,
in-memory native-AOT **SQLite 3.55.0** (`ext/sqlite/db`) for `/db`, `/queries`, `/fortunes`, and
`/updates`.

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
