# ext/http/server

Ergonomic HTTP/1.1 server helpers over `std/http/serve` and `ext/http/middleware`: validated
listener binding (`bind_server`), middleware-wrapped response writing (`send_with_middleware`),
and elapsed-time access logging (`log_request`).

## Permissions
- Only: `alloc, io, clock, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `bind_server(host: bytes, port: int) -> ServerListener`

Validates `0 <= port <= 65535`, binds a TCP listener via `std/http/serve::listen`, and returns a
`ServerListener { ok, fd, port }` carrying the resolved ephemeral port when `port == 0`.

### `close_server(listener: ServerListener) -> unit`

Closes `listener.fd` if open (`fd >= 0`).

### `send_with_middleware(cfd: int, mw: ext/http/middleware::ServerMiddleware, req_headers: bytes, resp_env: bytes, keep_alive: bool) -> bool`

Applies `ext/http/middleware::apply_server_middleware` to `resp_env` and writes the resulting
HTTP/1.1 response over socket `cfd` via `std/http/serve::write_envelope`.

### `read_single_request(cfd: int) -> std/http/serve::HttpRequest`

Reads one HTTP/1.1 request from an accepted socket `cfd` (empty leftover buffer) for
single-threaded accept loops.

### `send_single_response(cfd: int, resp_env: bytes) -> bool`

Writes `resp_env` over `cfd` with `Connection: close` so single-threaded servers do not stall
concurrent browser sockets waiting on keep-alive reuse.

### `send_single_with_middleware(cfd: int, mw: ext/http/middleware::ServerMiddleware, req_headers: bytes, resp_env: bytes) -> bool`

Applies `ext/http/middleware::apply_server_middleware` to `resp_env` and writes the response with
`Connection: close` for single-threaded browser-facing servers.

### `serve_single_with_handler(cfd: int, handler: ext/http/middleware::HttpHandler) -> bool`

Reads one HTTP/1.1 request from `cfd`, dispatches it through the closure `handler(method, target,
headers, body)`, and writes the returned response envelope with `Connection: close`.

### `log_request(method: bytes, target: bytes, status: int, start_ms: int) -> unit`

Computes elapsed milliseconds since `start_ms` via `std/time/clock::elapsed_ms` and prints a
formatted access log line to stdout.

### `bind_reuseport(host: bytes, port: int) -> ServerListener`

Validates `0 <= port <= 65535`, binds a `SO_REUSEPORT` TCP listener via
`std/http/serve::listen_reuseport` (backlog `4096`), and returns `ServerListener { ok, fd, port }`.

### `default_worker_count() -> int`

Detects online CPU count from `/sys/devices/system/cpu/online` on Linux (falling back to `4` on
macOS/Windows or restricted environments) and clamps the result to `1..=64`.

- Returns `1 <= result <= 64`

### `pool_new_sized(lfd: int, sig_fd: int, max_conns: int, in_cap: int, out_cap: int) -> ConnPool`

Allocates a high-concurrency per-worker non-blocking event-loop connection pool (`max_conns` clamped
to `1..=16384`, `in_cap` clamped to `512..=16384` / `<= 4096` above `2048` slots, `out_cap` clamped
to `512..=32768` / `<= 4096` above `2048` slots) backed by an `O(ready)` kernel readiness
multiplexer (`epoll` on Linux, `kqueue` on macOS, automatic `WSAPoll` fallback on Windows), an `O(1)`
free-slot stack, pre-allocated flat read/write slabs, cached RFC 7231 `Date` header, and non-blocking
mode enabled on `lfd`. Automatically registers `sig_fd` (tag `-2`) and `lfd` (tag `-1`) in the mux.

### `pool_new(lfd: int, sig_fd: int, max_conns: int) -> ConnPool`

Convenience constructor delegating to `pool_new_sized` with full slabs (`8 KB` read / `32 KB` write)
when `max_conns <= 512` and compact slabs (`2 KB` read / `4 KB` write) when `max_conns > 512` so
10,000+ concurrent connections fit comfortably within memory bounds.

### `pool_new_uring_sized(lfd: int, sig_fd: int, max_conns: int, in_cap: int, out_cap: int) -> ConnPool`

Opt-in Linux `io_uring` multishot connection pool constructor (`IORING_OP_ACCEPT` with
`IORING_ACCEPT_MULTISHOT`, batched `IORING_OP_RECV`/`IORING_OP_SEND`/`IORING_OP_CLOSE`, and
`IORING_OP_POLL_ADD` on `sig_fd`). Attempts `std/http/serve::uring_open` with a ring sized to
`clamp(max_conns * 2, 256, 4096)`; if `io_uring_setup` is unavailable or blocked (macOS, Windows,
restricted seccomp containers, or older kernels), transparently falls back to `pool_new_sized`
(`epoll`/`kqueue`/`WSAPoll`).

### `pool_new_uring(lfd: int, sig_fd: int, max_conns: int) -> ConnPool`

Convenience constructor delegating to `pool_new_uring_sized` with the same slab sizing heuristic as
`pool_new` and transparent fallback to `epoll`/`kqueue`/`WSAPoll`.

### `pool_using_mux(pool: ConnPool) -> bool`

Returns `true` when `pool` is backed by a live `O(ready)` kernel readiness multiplexer (`epoll` /
`kqueue`), or `false` when using `io_uring` or the portable `poll()` fallback (Windows).

### `pool_using_uring(pool: ConnPool) -> bool`

Returns `true` when `pool` is actively backed by a Linux `io_uring` multishot ring, or `false` when
running on `epoll`/`kqueue`/`WSAPoll`.

### `pool_rearm_recv(pool: ConnPool, slot: int) -> bool`

Queues the next asynchronous `IORING_OP_RECV` directly into `slot`'s slice of `pool.in_slab` when
`pool_using_uring(pool)` is `true` (no-op returning `true` on `epoll`/`kqueue`/`WSAPoll`). Safe
against duplicate arming while a receive is already in flight.

### `pool_close_after_send(pool: ConnPool, slot: int) -> unit`

Closes `slot` immediately if no outbound bytes remain, or (when `pool_using_uring(pool)` is `true`)
marks `slot` to close automatically as soon as its in-flight `IORING_OP_SEND` drains `out_slab`.

### `pool_active_count(pool: ConnPool) -> int`

Returns the current number of active client connections in `pool` in `O(1)` time.

### `pool_slot_in_cap(pool: ConnPool) -> int`

Returns the effective per-slot input slab capacity in bytes (`512 <= result <= 16384`).

- Returns `512 <= result <= 16384`

### `pool_update_date(pool: ConnPool, now_ms: int) -> bytes`

Refreshes `pool.date_hdr` via `std/http/wire::format_http_date` at most once per second and returns
the cached 29-byte RFC 7231 IMF-fixdate header value.

### `pool_accept_all(pool: ConnPool) -> int`

Drains incoming TCP connections from `pool.lfd` (`accept` until `EAGAIN`, up to 512 per tick),
enables `O_NONBLOCK` on each accepted socket, allocates a free slot in `O(1)` via the free-slot
stack (closing immediately if at capacity), registers the socket in `pool.mux_fd` (when active), and
returns the number of newly accepted connections.

### `pool_wait(pool: ConnPool, timeout_ms: int) -> int`

Waits up to `timeout_ms` milliseconds for I/O readiness across `pool.sig_fd`, `pool.lfd`, and all
active client connections in `O(ready)` time via `std/http/serve::mux_wait` (or automatically falls
back to `pool_build_poll` + `std/http/serve::poll_fds` when `pool.mux_fd < 0`). Populates
`pool.events_buf` with ready `(slot, revents)` pairs readable via `pool_ready_slot` and
`pool_ready_events`, returning ready count (`>= 0`) or `-1` on error/signal interruption.

### `pool_ready_slot(pool: ConnPool, idx: int) -> int`

Returns the ready slot tag at event index `idx` from the last `pool_wait` call (`-2` = signal fd,
`-1` = listener fd, `>= 0` = client slot, or `-3` if out of range).

### `pool_ready_events(pool: ConnPool, idx: int) -> int`

Returns the portable readiness bitmask (`POLL_IN | POLL_OUT | POLL_ERR | POLL_HUP`) at event index
`idx` from the last `pool_wait` call (or `0` if out of range).

### `pool_build_poll(pool: ConnPool) -> int`

Legacy fallback helper populating `pool.poll_fds` and `pool.poll_slots` with `pool.sig_fd` (if `>= 0`),
`pool.lfd`, and every active client connection (`POLL_IN`, plus `POLL_OUT` when unsent write bytes
are pending), returning the total descriptor count ready for `std/http/serve::poll_fds`.

### `pool_close_slot(pool: ConnPool, slot: int) -> unit`

Unregisters `slot`'s client socket from `pool.mux_fd` (when active), closes it (if open), returns
`slot` to the `O(1)` free-slot stack, and resets its input/output cursors. Safe against double-close.

### `pool_close_all(pool: ConnPool) -> unit`

Gracefully closes every active client socket in `pool` and closes `pool.mux_fd` (leaving `lfd` and
`sig_fd` for the caller).

### `pool_append_in(pool: ConnPool, slot: int, chunk: bytes, chunk_len: int) -> bool`

Appends `chunk[0..chunk_len)` into `slot`'s slice of the pre-allocated input slab; returns `false`
if the slot buffer would overflow `pool.in_cap`.

### `pool_compact_in(pool: ConnPool, slot: int, consumed: int) -> unit`

Discards the first `consumed` bytes from `slot`'s input buffer, shifting any trailing pipelined
bytes to the start of the slot slice.

### `pool_queue_out_slice(pool: ConnPool, slot: int, data: bytes, start: int, length: int) -> bool`

Zero-copy queues `data[start..start+length)` into `slot`'s pre-allocated output slab and arms
`POLL_OUT` in `pool.mux_fd` (if not already armed) so the next writable wakeup flushes them
non-blockingly.

### `pool_queue_out(pool: ConnPool, slot: int, data: bytes, start: int) -> bool`

Queues unsent tail bytes `data[start..len(data))` into `slot`'s pre-allocated output slab via
`pool_queue_out_slice` and arms `POLL_OUT` when using `mux_fd`.

### `pool_flush_out(pool: ConnPool, slot: int) -> int`

Attempts a zero-copy, zero-allocation non-blocking write of any queued output bytes for `slot` via
`std/http/serve::write_slice`, disarming `POLL_OUT` in `pool.mux_fd` once completely drained.
Returns `0` when completely flushed, `1` if more bytes remain (`EAGAIN`, keep `POLL_OUT` armed), or
`-1` on socket error.

### `pool_is_h2_preface(pool: ConnPool, slot: int) -> bool`

Returns `true` iff `slot`'s input slab slice currently contains at least 24 bytes starting with
the RFC 9113 HTTP/2 prior-knowledge client preface (`"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"`),
enabling zero-allocation HTTP/2 detection in `io_uring`/`epoll`/`kqueue` event loops.
