# tfb_bench/main

Multi-core **TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmark** server and built-in load
generator entrypoint (`--host`, `--port`, `--threads`, `--max-conns`, `--uring`, `--bench`).

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/async` (allow: `alloc, async`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, clock, fs, io, net`)
- `ext/pave` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, fs, io`)
- `ext/bench` (allow: `alloc, async, clock, fs, io, net`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`

Parses CLI flags (`--host`, `--port`, `--threads`, `--max-conns`, `--uring`, or `--bench --path ... --conns ...
--pipeline ... --duration ...`). In server mode, installs async-signal-safe `SIGINT`/`SIGTERM`
shutdown watching (`std/http/serve::signal_fd`), spawns `N` OS worker threads (each with its own
`SO_REUSEPORT` listener, non-blocking `epoll`/`kqueue`/`poll()` or opt-in Linux `io_uring` multishot
connection pool when `--uring` is passed with transparent fallback, 1 Hz cached RFC 7231 `Date` header,
and per-worker SQLite 3.55.0 instance), serves `/plaintext`, `/json`, `/db`, `/queries`, `/fortunes`,
`/updates`, and `/health` with full HTTP/1.1 keep-alive + pipelining, and shuts down gracefully on
`SIGINT`/`SIGTERM` with exit code `0`.

- Unchecked: `example application I/O or stateful demo handler`
