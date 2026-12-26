# ext/http/server

Low-level HTTP/1.1 server primitives (`ConnPool` over `epoll`/`kqueue`/`io_uring`, `bind_server` /
`bind_reuseport`, middleware-wrapped response writing `send_with_middleware`, single-connection
helpers, and elapsed-time access logging `log_request`).

> **Recommended default for new apps:** Use [`ext/http/app`](app.trn.v.md) (`serve_app` /
> `serve_app_listener` / `app_worker_run`) to get multi-core `SO_REUSEPORT` + `epoll`/`kqueue`/
> `io_uring`, zero-copy `Request` slices, reusable per-worker `JsonBuilder`/`StrBuf`/`DeflateScratch`
> response writers, lazy `4 MiB` large-request handling, and automatic per-request `arena_scope`
> reclamation out of the box without hand-writing a `ConnPool` loop.

## Permissions
- Only: `alloc, io, clock, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/fs` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Low-level listener & `ConnPool` primitives; for application servers prefer `ext/http/app::serve_app` or `bind_reuseport` + `ext/http/app::serve_app_listener` rather than hand-writing an `accept` loop.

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

### `parse_cpus_allowed_list(status_raw: bytes) -> int`

Parses the `Cpus_allowed_list:` entry from Linux `/proc/self/status` (e.g. `0-7` or `0,2,4-7`,
reflecting Docker `--cpuset-cpus` and `taskset` affinity) and returns the count of allowed logical
CPUs (`0..=1024`), or `0` if absent.

- Returns `0 <= result <= 1024`

| status_raw | returns |
| --- | --- |
| "Name:\tserver\nCpus_allowed_list:\t0-3\n" | 4 |
| "Cpus_allowed_list:\t0,2,4-7\n" | 6 |
| "Name:\tserver\n" | 0 |

### `parse_cgroup_cpu_max(raw: bytes) -> int`

Parses a Linux cgroup v2 `/sys/fs/cgroup/cpu.max` line (`"<quota> <period>"` or `"max <period>"`)
and returns `ceil(quota / period)` clamped to `1..=1024`, or `0` when unlimited (`"max"`) or
malformed.

- Returns `0 <= result <= 1024`

| raw | returns |
| --- | --- |
| "400000 100000\n" | 4 |
| "150000 100000\n" | 2 |
| "max 100000\n" | 0 |
| "" | 0 |

### `default_worker_count() -> int`

Detects the container-aware available CPU count on Linux by reading `/proc/self/status`
(`Cpus_allowed_list:`, honoring Docker `--cpuset-cpus` and `taskset`), falling back to
`/sys/devices/system/cpu/online`, and capping by any finite cgroup v2 quota in
`/sys/fs/cgroup/cpu.max` (falling back to `4` on macOS/Windows or restricted environments),
clamped to `1..=64`.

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

Opt-in Linux `io_uring` multishot connection pool constructor (`IORING_SETUP_SINGLE_ISSUER |
IORING_SETUP_DEFER_TASKRUN | IORING_SETUP_COOP_TASKRUN`, sparse `IORING_REGISTER_FILES` direct
descriptors, `IORING_REGISTER_PBUF_RING` + `IORING_RECV_MULTISHOT` zero-copy receive buffers,
batched `IORING_OP_SEND`/`IORING_OP_CLOSE`, and `IORING_OP_POLL_ADD` on `sig_fd`). Attempts
`std/http/serve::uring_open` with a ring sized to `clamp(max_conns * 2, 256, 4096)`; if
`io_uring_setup` is unavailable or blocked (macOS, Windows, restricted seccomp containers, or older
kernels), transparently falls back to `pool_new_sized` (`epoll`/`kqueue`/`WSAPoll`).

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

Ensures an asynchronous receive is armed on `slot` when `pool_using_uring(pool)` is `true`
(`IORING_RECV_MULTISHOT` using the registered provided buffer ring when available, falling back to
one-shot `IORING_OP_RECV` into `pool.in_slab`; no-op returning `true` when already armed or on
`epoll`/`kqueue`/`WSAPoll`).

### `pool_slot_pbuf_bid(pool: ConnPool, slot: int) -> int`

Returns the active provided buffer ID (`>= 0`) borrowed by `slot` from `pool.pbuf_slab`, or `-1`
when `slot`'s input is in `pool.in_slab` or empty.

- Returns `result >= -1`
- When `slot < 0`, returns `result == -1`

### `pool_slot_pbuf_len(pool: ConnPool, slot: int) -> int`

Returns the number of received bytes currently stored in `slot`'s borrowed provided buffer slice
(or `0` if none).

- Unchecked: `reads live ConnPool io_uring PBUF state (0 is valid when empty); covered by E2E io_uring suite`

### `pool_slot_pbuf_off(pool: ConnPool, slot: int) -> int`

Returns the starting byte offset inside `pool.pbuf_slab` for `slot`'s borrowed provided buffer
slice, or `-1` when no provided buffer is active on `slot`.

- Returns `result >= -1`
- When `slot < 0`, returns `result == -1`

### `pool_release_pbuf(pool: ConnPool, slot: int) -> unit`

Returns `slot`'s borrowed provided buffer back to the kernel's `io_uring` buffer ring via a
zero-syscall user-space ring update (`URING_OP_PBUF_RETURN`) and clears `slot`'s borrowed state.

- Unchecked: `mutates io_uring provided-buffer ring via net effect; covered by E2E io_uring suite`

### `pool_out_begin(pool: ConnPool, slot: int) -> int`

Prepares `slot`'s slice of `pool.out_slab` for direct zero-copy response writing (compacting any
unsent prefix when no `io_uring` send is in flight) and returns the starting write byte offset in
`pool.out_slab`, or `-1` if `slot` is invalid.

- Returns `result >= -1`
- When `slot < 0`, returns `result == -1`

### `pool_out_avail(pool: ConnPool, slot: int) -> int`

Returns the remaining free byte capacity in `slot`'s slice of `pool.out_slab` (`>= 0`).

- Unchecked: `reads live ConnPool output slab cursor (0 is valid when full); covered by E2E suite`

### `pool_out_commit(pool: ConnPool, slot: int, written: int) -> bool`

Commits `written` bytes written directly into `pool.out_slab` starting at `pool_out_begin(pool,
slot)` and schedules an asynchronous `io_uring` send (or arms `POLL_OUT` on `mux_fd`). Returns
`false` if `slot` or `written` is out of bounds.

- Unchecked: `schedules io_uring send or mux POLL_OUT via net effect; covered by E2E suite`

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

### `pool_accept_batch(pool: ConnPool, max_accept: int) -> int`

Drains up to `clamp(max_accept, 1, 512)` incoming TCP connections from `pool.lfd` (`accept` until
`EAGAIN`), enables `O_NONBLOCK` on each accepted socket, allocates a free slot in `O(1)`, registers
the socket in `pool.mux_fd` (when active), and returns the number of newly accepted connections.
Bounding `max_accept` allows multiple worker threads sharing a single listener (macOS/Windows) to
balance accepted connections fairly across cores.

- Unchecked: `accepts live TCP connections via net effect (0 is valid on EAGAIN); covered by E2E suite`

### `pool_accept_all(pool: ConnPool) -> int`

Convenience wrapper calling `pool_accept_batch(pool, 512)` for per-worker `SO_REUSEPORT` listeners.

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

### `pool_detach_slot(pool: ConnPool, slot: int) -> int`

Detaches an upgraded socket (SSE or WebSocket) from `pool`'s `epoll`/`kqueue`/`io_uring` slot
table **without closing the underlying file descriptor**, returning the raw socket `fd` (or `-1` if
invalid) so the caller owns its long-lived streaming lifecycle.

- Unchecked: `detaches OS socket descriptor from epoll/kqueue mux without closing fd`

### `pool_is_h2_preface(pool: ConnPool, slot: int) -> bool`

Returns `true` iff `slot`'s input slab slice currently contains at least 24 bytes starting with
the RFC 9113 HTTP/2 prior-knowledge client preface (`"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"`),
enabling zero-allocation HTTP/2 detection in `io_uring`/`epoll`/`kqueue` event loops.

### `sendfile_slice(out_fd: int, in_fd: int, off: int, length: int) -> int`

Zero-copy kernel file-to-socket transfer of up to `length` bytes from open file descriptor `in_fd`
at byte offset `off` directly to socket descriptor `out_fd` (`sendfile(2)` on Linux, stacked
`pread`+`write` on macOS, returns `-1` on Windows for caller fallback). Returns bytes transferred
(`>= 0`), `-2` (`WRITE_EAGAIN`) on non-blocking socket backpressure, or `-1` on error/unsupported.

- Unchecked: `delegates to OS fs.sendfile kernel transfer syscall`

### `sendfile_all(out_fd: int, in_fd: int, off: int, length: int) -> bool`

Transfers all `length` bytes from open file descriptor `in_fd` starting at `off` to socket `out_fd`
using `fs.sendfile` (looping across partial transfers and `WRITE_EAGAIN` via `poll_fds`), with an
automatic portable `std/fs/direct::pread` + `std/http/serve::write_slice` fallback whenever
`fs.sendfile` returns `-1` (such as on Windows). Returns `true` iff all `length` bytes were sent.

- Given `off >= 0 and length >= 0`
- Unchecked: `loops over OS fs.sendfile / pread / tcp_write_slice / poll_fds syscalls`

### `file_size_fd(fd: int) -> int`

Determines the exact byte size of an open read-only file descriptor `fd` using O(log N) positional
`pread` probing without allocating or reading the file contents into memory.

- Returns `result >= 0`
- Unchecked: `binary-searches OS file size via positional fs.pread`

### `pool_watch_fd(pool: ConnPool, fd: int, events: int, tag: int) -> bool`

Registers an arbitrary non-blocking external file descriptor `fd` (e.g. PostgreSQL `pg_fd`, Redis,
Kafka, NATS, or upstream HTTP proxy socket) on `pool`'s worker event loop (`epoll`/`kqueue` and
portable `poll_fds` fallback) under negative caller tag `tag <= -100` so `pool_wait` wakes the
worker whenever `fd` is readable or writable. Supports up to `64` external descriptors per pool.

- Given `tag <= -100`
- Unchecked: `registers external OS fd into ConnPool mux_fd and fallback poll table`

### `pool_mod_fd(pool: ConnPool, fd: int, events: int, tag: int) -> bool`

Updates the watched readiness mask (`POLL_IN` / `POLL_OUT`) for an already-registered external file
descriptor `fd` (e.g. arming `POLL_OUT` when an outbound pipeline has staged bytes and disarming it
once drained).

- Given `tag <= -100`
- Unchecked: `modifies external OS fd event mask in ConnPool mux_fd and fallback poll table`

### `pool_unwatch_fd(pool: ConnPool, fd: int) -> unit`

Removes external file descriptor `fd` from `pool`'s worker event loop without closing `fd`.

- Unchecked: `removes external OS fd from ConnPool mux_fd and fallback poll table`

### `pool_slot_token(pool: ConnPool, slot: int) -> int`

Returns the current monotonic generation token (`>= 0`) for active client connection `slot`, or
`-1` if `slot` is closed/invalid. Pair with `pool_slot_valid` or `pool_write_slot_response` to
prevent ABA response cross-talk when a client disconnects while an async backend query is in flight.

- Returns `result >= -1`
- When `slot < 0`, returns `result == -1`

### `pool_slot_valid(pool: ConnPool, slot: int, token: int) -> bool`

Returns `true` iff `slot` is still open and its generation token matches `token`.

- When `token < 0`, returns `not result`
- When `slot < 0`, returns `not result`
- Unchecked: `compares live ConnPool fds and slot_gen buffers; positive path covered by ConnPool mux test suite`

### `pool_write_slot_response(pool: ConnPool, slot: int, token: int, data: bytes, off: int, length: int, close_after: bool) -> bool`

ABA-safe asynchronous response emitter for a deferred client connection: verifies
`pool_slot_valid(pool, slot, token)`, writes `data[off..off + length)` immediately when no prior
output is queued (or queues any unsent remainder into `slot`'s `out_slab` and arms `POLL_OUT`), and
closes `slot` once flushed when `close_after` is `true`. Returns `false` if `slot` is stale/closed
or write/queue fails.

- Given `0 <= off and 0 <= length and off <= len(data) and length <= len(data) - off`
- Unchecked: `writes or queues async response onto live ConnPool client socket via net effect`

### `pending_queue_new(cap: int) -> PendingQueue`

Creates a fixed-capacity (`1..=4096`) FIFO ring buffer storing `(slot, token, tag, flags)` tuples
for any pipelined backend protocol (PostgreSQL Extended Query pipeline, Redis RESP3 pipeline,
HTTP/1.1 upstream proxy) with zero per-request allocations.

- Returns `result.count == 0 and 1 <= result.cap and result.cap <= 4096`

### `pending_queue_len(q: PendingQueue) -> int`

Returns the number of queued in-flight continuations currently stored in `q`.

- Returns `result >= 0 and (q.count < 0 or result == q.count)`

### `pending_queue_push(q: PendingQueue, slot: int, token: int, tag: int, flags: int) -> bool`

Appends `(slot, token, tag, flags)` to the tail of `q` in O(1) time with zero allocations. Returns
`false` when `q` is full.

- When `old(q.count) >= old(q.cap)`, returns `not result`
- When `1 <= old(q.cap) <= 4096 and 0 <= old(q.count) < old(q.cap) and 0 <= old(q.head) < old(q.cap) and len(old(q.slots)) >= old(q.cap) and len(old(q.tokens)) >= old(q.cap) and len(old(q.tags)) >= old(q.cap) and len(old(q.flags)) >= old(q.cap)`, returns `result and q.count == old(q.count) + 1`

### `pending_queue_pop(q: PendingQueue, out4: buf) -> bool`

Pops the oldest `(slot, token, tag, flags)` entry from `q` into `out4[0..4)` in O(1) time and
returns `true`, or returns `false` when `q` is empty.

- Given `len(out4) >= 4`
- When `old(q.count) <= 0`, returns `not result`
- When `1 <= old(q.cap) <= 4096 and 1 <= old(q.count) <= old(q.cap) and 0 <= old(q.head) < old(q.cap) and len(old(q.slots)) >= old(q.cap) and len(old(q.tokens)) >= old(q.cap) and len(old(q.tags)) >= old(q.cap) and len(old(q.flags)) >= old(q.cap)`, returns `result and q.count == old(q.count) - 1`

### `pending_queue_clear(q: PendingQueue) -> unit`

Resets `q` to empty (`head = 0`, `count = 0`) in O(1) time (e.g. on backend connection reset).

- Returns `q.head == 0 and q.count == 0`
