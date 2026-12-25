# std/http/serve

Standalone native TCP HTTP/1.1 server primitives (`listen`, `listener_fd`, `listener_port`,
`accept`, `close`, `read_request`, `write_all`, `write_envelope`, `write_chunked`, `write_error`)
built on `net.tcp_*`, `std/http/wire`, and `std/http/server`. Designed to run inside per-connection
`(arena_scope ...)` blocks for constant-memory keep-alive serving.

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    serve["std/http/serve"] -->|pure| std_core["std/core"]
    serve -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 28 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Low-level TCP socket and HTTP/1.1 framing primitives (`writev_slices`, `writev_all`). Do NOT build application servers with manual `accept` loops here — prefer `ext/http/app::serve_app` or `ext/http/server::bind_reuseport` + `ext/http/app::serve_app_listener` for multi-core `epoll`/`kqueue`/`io_uring`, keep-alive pipelining, and automatic per-request `(arena_scope ...)`.

## Behavior

### `listen(host: bytes, port: int) -> int`

Parses IPv4 `host` (or `"localhost"`) and binds a TCP listener on `port` (`0` selects an OS-assigned ephemeral port). Returns packed `(actual_port << 32) | fd` (`>= 0`) on success, or `-1` on invalid host/port or bind failure.

### `listener_fd(packed: int) -> int`

Extracts the listener socket descriptor from a non-negative `listen` result (or `-1` if `packed < 0`).

| packed | returns |
| --- | --- |
| -1 | -1 |

### `listener_port(packed: int) -> int`

Extracts the bound TCP port (`0..=65535`) from a non-negative `listen` result (or `-1` if `packed < 0`).

| packed | returns |
| --- | --- |
| -1 | -1 |

### `accept(lfd: int) -> int`

Accepts the next incoming TCP client connection on listener `lfd`, returning client fd `>= 0` or `-1` on error.

### `close(fd: int) -> unit`

Closes a TCP listener or client socket descriptor.

### `read_request(cfd: int, leftover: bytes) -> HttpRequest`

Reads one complete HTTP/1.1 (or HTTP/1.0) request from client socket `cfd` starting with any buffered `leftover` bytes from a prior keep-alive request. Supports both `Content-Length` and `Transfer-Encoding: chunked` request bodies (up to 4 MiB) and returns any trailing pipelined bytes in `result.leftover`. Sets `result.eof == true` on clean client disconnect.

### `write_all(cfd: int, data: bytes) -> bool`

Writes all bytes of `data` to client socket `cfd`, looping across partial socket writes until complete. Returns `true` on success or `false` on write failure.

### `write_envelope(cfd: int, env: bytes, keep_alive: bool) -> bool`

Formats a `std/http/server` response envelope via `std/http/wire::format_http_response` and writes it completely to `cfd`.

### `write_chunked(cfd: int, status: int, content_type: bytes, body: bytes, keep_alive: bool) -> bool`

Formats and writes a `Transfer-Encoding: chunked` HTTP/1.1 response to `cfd`.

### `write_error(cfd: int, status: int, keep_alive: bool, message: bytes) -> bool`

Formats a JSON error envelope via `std/http/server::error_json(status, message)` and writes it to `cfd`.

### `listen_reuseport(host: bytes, port: int) -> int`

Binds a TCP listener on `(host, port)` with `SO_REUSEADDR` and `SO_REUSEPORT` (Linux/macOS;
`SO_REUSEADDR` on Windows) and a `4096`-entry listen backlog so multiple OS worker threads can
accept connections in parallel on the same port. Returns packed `(actual_port << 32) | fd` or `-1`.

### `set_nonblock(fd: int, enable: bool) -> bool`

Enables (`enable == true`) or disables (`enable == false`) non-blocking I/O (`O_NONBLOCK` /
`FIONBIO`) on socket `fd`. Returns `true` on success.

### `pack_poll_fd(fd: int, events: int) -> int`

Packs `(fd, events)` into the portable 64-bit `poll()` word layout (`fd` in low 32 bits, `events`
in bits `32..47`, `revents` cleared in bits `48..63`).

### `poll_entry_fd(entry: int) -> int`

Extracts the signed 32-bit file descriptor from a 64-bit `poll()` entry.

### `poll_entry_revents(entry: int) -> int`

Extracts the 16-bit returned event bitmask (`POLL_IN = 1`, `POLL_OUT = 4`, `POLL_ERR = 8`,
`POLL_HUP = 16`) from a 64-bit `poll()` entry.

### `poll_fds(fds: buf, count: int, timeout_ms: int) -> int`

Waits up to `timeout_ms` milliseconds for I/O readiness across the first `count` (`<= 1024`) packed
entries in `fds`, updating each entry's returned event mask in place. Returns ready count (`>= 0`)
or `-1` on error/signal interruption.

### `recv_into(fd: int, dst: bytes) -> int`

Performs a zero-allocation non-blocking read into `dst`, returning bytes read (`> 0`), `0` on clean
EOF, `-1` on `EAGAIN`/`EWOULDBLOCK`, or `-2` on socket error.

### `write_raw(fd: int, data: bytes) -> int`

Writes `data` to `fd` with `MSG_NOSIGNAL` (Linux) / `SO_NOSIGPIPE` (macOS), returning bytes written
(`>= 0`), `-2` on `EAGAIN`/`EWOULDBLOCK` before any byte was written, or `-1` on socket error.

### `write_slice(fd: int, data: bytes, off: int, length: int) -> int`

Zero-copy, length-bounded socket write of `data[off..off+length)` with `MSG_NOSIGNAL` (Linux) /
`SO_NOSIGPIPE` (macOS) / Winsock `send` (Windows). Validates `0 <= off <= len(data)` and
`0 <= length <= len(data) - off` before issuing the syscall. Returns bytes written (`>= 0`), `-2`
(`WRITE_EAGAIN`) on non-blocking backpressure before any byte was written, or `-1` (`WRITE_ERR`) on
invalid range or socket error.

### `writev_slices(fd: int, b1: bytes, b2: bytes, meta: buf) -> int`

Zero-allocation 2-slice scatter-gather socket write sending `b1[meta[0]..meta[0]+meta[1])` followed
by `b2[meta[2]..meta[2]+meta[3])` in a single syscall (`sendmsg(MSG_NOSIGNAL)` on Linux, `writev`
on macOS, two back-to-back Winsock `send` calls on Windows). Validates `len(meta) >= 4` and both
slice bounds before issuing the syscall. Returns total bytes written (`>= 0`), `-2` (`WRITE_EAGAIN`)
on non-blocking backpressure before any byte was written, or `-1` (`WRITE_ERR`) on invalid range or
socket error.

- Given `len(meta) >= 4`
- Unchecked: `delegates to OS net.writev scatter-gather socket syscall`

### `writev_all(fd: int, b1: bytes, off1: int, len1: int, b2: bytes, off2: int, len2: int) -> bool`

Writes `b1[off1..off1+len1)` followed by `b2[off2..off2+len2)` completely to `fd` using zero-copy
scatter-gather `net.writev` (and `write_slice` for any remaining tail of `b2`), looping across
partial writes and `WRITE_EAGAIN` (`poll_fds` with 5 s timeout). Returns `true` iff all
`len1 + len2` bytes were written.

- Given `0 <= off1 and 0 <= len1 and off1 <= len(b1) and len1 <= len(b1) - off1 and 0 <= off2 and 0 <= len2 and off2 <= len(b2) and len2 <= len(b2) - off2`
- Unchecked: `loops over OS net.writev / net.tcp_write_slice / poll_fds syscalls`

### `mux_create() -> int`

Creates an `O(ready)` OS readiness multiplexer (`epoll_create1(EPOLL_CLOEXEC)` on Linux, `kqueue()`
with `FD_CLOEXEC` on macOS) and returns its descriptor (`>= 0`), or `-1` on platforms that fall back
to `poll_fds` (Windows).

### `mux_ctl(mux_fd: int, op: int, fd: int, events: int, tag: int) -> bool`

Registers (`op = MUX_ADD = 1`), removes (`op = MUX_DEL = 2`), or updates (`op = MUX_MOD = 3`)
descriptor `fd` inside `mux_fd` with portable interest mask `events` (`POLL_IN = 1`, `POLL_OUT = 4`,
optional `MUX_ET = 256`) and opaque 64-bit user `tag` returned verbatim by `mux_wait`. Returns
`true` on success.

### `mux_wait(mux_fd: int, out_buf: buf, max_events: int, timeout_ms: int) -> int`

Waits up to `timeout_ms` milliseconds (`< 0` = block indefinitely) for ready events on `mux_fd` in
`O(ready)` time, writing up to `min(max_events, len(out_buf) / 2, 128)` pairs `[tag, revents]` into
`out_buf` (`out_buf[2*i] = tag`, `out_buf[2*i+1] = revents`). Returns ready event count (`>= 0`) or
`-1` on error/signal interruption.

### `mux_close(mux_fd: int) -> unit`

Closes an `O(ready)` readiness multiplexer descriptor created by `mux_create` (no-op if `< 0`).

### `signal_fd() -> int`

Registers async-signal-safe `SIGINT`/`SIGTERM` graceful shutdown watching (and blocks `SIGPIPE` on
Linux/macOS), returning a pollable descriptor (`signalfd4` on Linux, `kqueue` `EVFILT_SIGNAL` on
macOS) or `-1` on platforms without pollable signal fds (Windows).

### `parse_buffered_request_at(raw: bytes, start: int, end_pos: int, out_consumed: buf) -> HttpRequest`

Parses one complete HTTP/1.1 (or HTTP/1.0) request directly from `raw[start..end_pos)` without any
socket I/O, supporting both `Content-Length` and `Transfer-Encoding: chunked` bodies as well as
HTTP/1.1 pipelining. Writes the consumed byte count into `out_consumed[0]` (`> 0` on complete
request, `0` if more bytes are needed, `-1` on malformed request with error status in `result.status`).

- Given `len(out_consumed) >= 1`

### `uring_open(entries: int) -> int`

Creates an opt-in Linux `io_uring` socket submission/completion ring (`16 <= entries <= 4096`) via
`net.uring_setup`. Returns an opaque positive ring handle (`> 0`) on Linux kernels where
`io_uring_setup` is permitted, or `-1` on macOS, Windows, restricted seccomp sandboxes, or invalid
`entries`.

### `uring_pack_sqe(ops: buf, idx: int, op_kind: int, fd: int, off: int, length: int, tag: int) -> bool`

Packs one 4-word SQE descriptor `[op_kind, fd, (off << 32) | (length & 0xFFFFFFFF), tag]` into
`ops[idx*4 .. idx*4+3]` (`op_kind`: `URING_OP_ACCEPT_MULTI = 1`, `URING_OP_RECV = 2`,
`URING_OP_SEND = 3`, `URING_OP_POLL_ADD = 4`, `URING_OP_CLOSE = 5`, `URING_OP_CANCEL = 6`,
`URING_OP_REG_PBUF = 7`, `URING_OP_RECV_MULTI = 8`, `URING_OP_PBUF_RETURN = 9`).
Returns `false` if `idx`, `off`, or `length` is out of range.

### `uring_queue(ring: int, ops: buf, count: int, slab: bytes) -> int`

Queues up to `count` packed SQE descriptors from `ops` into `ring`'s user-space submission queue
without performing any syscall (`URING_OP_RECV` and `URING_OP_SEND` slice bounds are validated
against `slab`). Returns queued SQE count (`0..=count`) or `-1` on invalid ring/bounds.

### `uring_enter(ring: int, cqe_out: buf, max_cqes: int, timeout_ms: int) -> int`

Publishes queued SQEs, submits and/or waits up to `timeout_ms` milliseconds (`0` = non-blocking,
`< 0` = wait indefinitely) via `io_uring_enter` (`IORING_ENTER_EXT_ARG` for timed waits), and
reaps up to `min(max_cqes, len(cqe_out) / 3, 256)` completions into `cqe_out` as 3-word records
`[tag, res, flags]`. Returns reaped CQE count (`>= 0`) or `-1` on error.

### `uring_cqe_tag(cqe_out: buf, idx: int) -> int`

Returns the 64-bit user `tag` (`user_data`) of completion `idx` in `cqe_out`, or `0` if out of bounds.

### `uring_cqe_res(cqe_out: buf, idx: int) -> int`

Returns the signed 32-bit kernel result `res` of completion `idx` in `cqe_out`, or `-1` if out of bounds.

### `uring_cqe_flags(cqe_out: buf, idx: int) -> int`

Returns the 32-bit CQE `flags` bitmask (`URING_CQE_F_BUFFER = 1`, `URING_CQE_F_MORE = 2`) of completion `idx` in `cqe_out`, or `0` if out of bounds.

### `uring_cqe_bid(flags: int) -> int`

Extracts the 16-bit provided buffer ID (`(flags >> 16) & 0xFFFF`) from a `URING_CQE_F_BUFFER` completion's `flags`.

- Returns `0 <= result <= 65535`

| flags | returns |
| --- | --- |
| 0 | 0 |
| 131075 | 2 |

### `uring_close(ring: int) -> unit`

Unmaps the SQ/CQ/SQE rings and closes `ring`'s kernel file descriptor (no-op if `ring <= 0`).
