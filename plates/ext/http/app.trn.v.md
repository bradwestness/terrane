# ext/http/app

High-level, zero-allocation multi-core HTTP/1.1 application runtime for Terrane web services,
REST APIs, Pave SSR apps, and benchmarks. Combines `SO_REUSEPORT` worker sharding,
`epoll`/`kqueue`/`io_uring` connection pooling (`ext/http/server`), pipelined `tx_buf`/`out_slab`
batching, zero-copy `Request` slices, streaming templated `Response` writers with per-worker
1-second cached RFC 9110 `Date` headers and reusable `StrBuf`, `JsonBuilder`, and `DeflateScratch`
buffers, lazy `4 MiB` large-request handling, and automatic per-request `arena_scope` reclamation
so handlers cannot leak the worker arena.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/compress` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, net`)
- `std/io` (allow: `alloc, io`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max fn lines: <= 150
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Default multi-core HTTP/1.1 runtime for all web services, REST APIs, and Pave SSR apps; always prefer `serve_app` / `serve_app_listener` / `app_worker_run` over manual `std/http/serve::accept` loops.
- Use zero-copy `Request` slice helpers (`req_is`, `req_path_suffix`, `req_query_i64`, `req_header_bytes`, `req_headers_bytes`, `req_target_bytes`, `req_body_decoded`) and reusable per-worker writers (`res_jb`/`res_send_jb_auto_gzip`, `res_sb`/`res_send_sb`, `res_header`, `res_set_cookie`, `res_redirect_status`, `res_static_file`) instead of chaining `std/http/server::with_header`.
- Every handler runs inside an automatic per-request `(arena_scope ...)`; allocate long-lived resources (DB pools, `JwksCache`, `BrotliScratch`, `OpsMetrics`, `PubSubHub`) once before calling `serve_app_listener`.
- For `--port 0` ephemeral binding with a startup banner, call `ext/http/server::bind_reuseport` then `serve_app_listener`; for SSE/WebSockets, detach the live socket via `res_upgrade_sse` or `res_hijack`.

## Behavior

### `req_method_is(req: Request, method: bytes) -> bool`

Zero-allocation check comparing the request HTTP method slice against `method` (e.g. `"GET"`, `"POST"`).

- Unchecked: `zero-copy slice comparison against Request.raw method span`

### `req_path_is(req: Request, path: bytes) -> bool`

Zero-allocation check comparing the request path slice (excluding query string) against `path`.

- Unchecked: `zero-copy slice comparison against Request.raw path span`

### `req_is(req: Request, method: bytes, path: bytes) -> bool`

Zero-allocation route matcher returning `true` iff both HTTP method and path match exactly.

- Unchecked: `combines req_method_is and req_path_is on Request.raw spans`

### `req_path_starts_with(req: Request, prefix: bytes) -> bool`

Zero-allocation prefix matcher returning `true` iff the request path begins with `prefix`.

- Unchecked: `zero-copy prefix check on Request.raw path span`

### `req_method_bytes(req: Request) -> bytes`

Returns a zero-copy `bytes` subslice of the request HTTP method.

- Unchecked: `returns subslice_bytes of Request.raw method span`

### `req_path_bytes(req: Request) -> bytes`

Returns a zero-copy `bytes` subslice of the request path (excluding query string).

- Unchecked: `returns subslice_bytes of Request.raw path span`

### `req_target_bytes(req: Request) -> bytes`

Returns a zero-copy `bytes` subslice of the full request target (`path` plus `?query` when
present) directly from `req.raw` with zero allocation.

- Unchecked: `returns subslice_bytes of Request.raw path and query span`

### `req_path_suffix(req: Request, prefix: bytes) -> bytes`

Returns a zero-copy `bytes` subslice of the request path after `prefix` (e.g. `"/user/"` -> `"42"`),
or `""` if the path does not begin with `prefix`.

- Unchecked: `returns subslice_bytes of Request.raw path tail after prefix`

### `req_is_keep_alive(req: Request) -> bool`

Returns `true` iff the parsed HTTP/1.1 or HTTP/1.0 connection is keep-alive.

- Unchecked: `reads bit 0 of Request.flags`

### `req_is_chunked(req: Request) -> bool`

Returns `true` iff the request arrived with `Transfer-Encoding: chunked`.

- Unchecked: `reads bit 1 of Request.flags`

### `req_has_query(req: Request) -> bool`

Returns `true` iff the request target included a non-empty query string.

- Returns `result == (req.query_len > 0)`

### `req_query_i64(req: Request, key: bytes, def: int) -> int`

Zero-allocation signed 64-bit integer query parameter lookup via `std/http/wire::parse_query_i64_slice`,
returning `def` if `key` is absent or malformed.

- Unchecked: `delegates to verified std/http/wire::parse_query_i64_slice over Request.raw query span`

### `req_query_span(req: Request, key: bytes, out_span: buf) -> bool`

Zero-allocation query parameter slice lookup writing `[val_off, val_len]` into `out_span[0..2)`.

- Given `len(out_span) >= 2`
- Unchecked: `delegates to verified std/http/wire::find_query_slice over Request.raw query span`

### `req_header_span(req: Request, name: bytes, out_span: buf) -> bool`

Zero-allocation case-insensitive HTTP header lookup writing `[val_off, val_len]` (OWS-trimmed)
into `out_span[0..2)`.

- Given `len(out_span) >= 2`
- Unchecked: `delegates to verified std/http/wire::find_header_slice over Request.raw header span`

### `req_header_bytes(req: Request, name: bytes) -> bytes`

Returns a zero-copy `bytes` view of the trimmed header value for `name` (or `""` if absent).

- Unchecked: `returns trimmed header value subslice from Request.raw via req_header_span`

### `req_headers_bytes(req: Request) -> bytes`

Returns a zero-copy `bytes` subslice of the raw HTTP/1.1 header block (`Header: value\r\n...`)
after the request line directly from `req.raw` (or `""` if empty), suitable for zero-allocation
bridging into `std/http/server::header_value`, `ext/http/middleware::apply_server_middleware`,
or embedded static asset routers.

- Unchecked: `returns raw header lines subslice after first LF up to Request.head_e`

### `req_accepts_encoding(req: Request, token: bytes) -> bool`

Zero-allocation RFC 9110 `Accept-Encoding` check for `token` (e.g. `"gzip"`, `"br"`), skipping
header scanning entirely when no `Accept-Encoding` header was present on the request.

- Unchecked: `fast-paths on Request.flags bit 2 then delegates to verified header token scanner`

### `req_body_off(req: Request) -> int`

Returns the starting byte offset of the raw request body inside `req.raw`.

- Returns `result >= 0 and (req.head_e < 0 or result == req.head_e) and (req.head_e >= 0 or result == 0)`

### `req_body_len(req: Request) -> int`

Returns the byte length of the raw request body inside `req.raw`.

- Returns `result >= 0 and (req.head_e < 0 or req.req_e < req.head_e or result == req.req_e - req.head_e) and ((req.head_e >= 0 and req.req_e >= req.head_e) or result == 0)`

### `req_body_decoded(req: Request) -> bytes`

Returns the request body bytes: zero-copy `subslice_bytes` for `Content-Length` bodies, or
transparently decoded bytes for `Transfer-Encoding: chunked` bodies (empty on malformed chunks).

- Unchecked: `returns zero-copy body subslice or decoded chunked body from Request.raw`

### `res_empty(res: Response, status: int) -> unit`

Emits an empty-body `text/plain` response with HTTP status `status` directly into the connection
output buffer using pre-rendered templates whenever possible.

- Unchecked: `writes HTTP/1.1 wire response into Response.dst or socket`

### `res_header(res: Response, name: bytes, value: bytes) -> unit`

Queues a response header (`<name>: <value>\r\n`) into `res`'s reusable per-worker header buffer
(zero heap allocation; rejects invalid names and strips CR/LF from values to prevent header
injection). Any subsequent `res_empty`, `res_text`, `res_json*`, `res_html*`, `res_bytes_slice`,
`res_send_sb`, `res_send_jb`, or `res_redirect_status` call emits all queued headers in one pass
with zero body copies.

- Unchecked: `appends sanitized HTTP header into reusable Response.hdr_buf`

### `res_set_cookie(res: Response, cookie: bytes) -> unit`

Convenience wrapper queuing a `Set-Cookie` header via `res_header` (may be called multiple times on
the same response).

- Unchecked: `queues Set-Cookie header in Response.hdr_buf`

### `res_redirect_status(res: Response, status: int, location: bytes, body: bytes) -> unit`

Queues `Location: <location>` (sanitizing CR/LF) and emits a redirect response (`302`, `303`,
`307`, `308`, etc.) together with any queued `Set-Cookie` or custom headers in one zero-copy pass.

- Unchecked: `emits redirect status with Location and queued headers into Response.dst`

### `res_text(res: Response, status: int, body: bytes) -> unit`

Emits a `text/plain` response with `body` directly into the connection output buffer with zero
envelope allocations on `200`/`400`/`404`.

- Unchecked: `writes templated HTTP/1.1 text/plain response into Response.dst or socket`

### `res_i64(res: Response, status: int, value: int) -> unit`

Formats signed 64-bit `value` into the worker's reusable numeric buffer and emits a `text/plain`
response with zero heap allocations.

- Unchecked: `formats i64 into reusable num_buf and emits templated text/plain response`

### `res_json_slice(res: Response, status: int, body: bytes, off: int, length: int) -> unit`

Zero-copy `application/json` writer emitting `body[off..off + length)` directly into the
connection output buffer with zero envelope allocations.

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `writes templated application/json response slice into Response.dst or socket`

### `res_json(res: Response, status: int, body: bytes) -> unit`

Emits an `application/json` response with `body` directly into the connection output buffer.

- Unchecked: `delegates to res_json_slice over full body`

### `res_json_precompressed_slice(res: Response, status: int, encoding: bytes, body: bytes, off: int, length: int) -> unit`

Zero-copy writer emitting an already-compressed JSON slice `body[off..off + length)` with
`Content-Encoding: br` or `Content-Encoding: gzip` and `Vary: Accept-Encoding` directly via
compile-time `.rodata` templates (used by opt-in `ext/http/brotli` and pre-compressed caches).

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `writes templated pre-compressed application/json response slice into Response.dst or socket`

### `res_json_auto_gzip_slice(res: Response, req: Request, status: int, body: bytes, off: int, length: int) -> unit`

Emits `body[off..off + length)` as `application/json`, transparently compressing with the worker's
reusable `DeflateScratch` (`Content-Encoding: gzip`, `Vary: Accept-Encoding`) when `req` accepts
`gzip` and `status == 200` with zero per-request table allocations.

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `negotiates gzip via req_accepts_encoding and compresses with reusable DeflateScratch`

### `res_html_slice(res: Response, status: int, body: bytes, off: int, length: int) -> unit`

Zero-copy `text/html; charset=utf-8` writer emitting `body[off..off + length)` directly into the
connection output buffer.

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `writes templated text/html response slice into Response.dst or socket`

### `res_html(res: Response, status: int, body: bytes) -> unit`

Emits a `text/html; charset=utf-8` response with `body` directly into the connection output buffer.

- Unchecked: `delegates to res_html_slice over full body`

### `res_bytes_auto_gzip_slice(res: Response, req: Request, status: int, content_type: bytes, body: bytes, off: int, length: int) -> unit`

Emits `body[off..off + length)` with `content_type`, transparently gzip-compressing with the
worker's reusable `DeflateScratch` (`Content-Encoding: gzip`, `Vary: Accept-Encoding`) when
`status == 200`, `length >= 512`, `req` accepts `gzip`, and compression strictly reduces payload
size; falls back to uncompressed `res_bytes_slice` otherwise.

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `negotiates gzip via req_accepts_encoding and compresses with reusable DeflateScratch`

### `res_bytes_auto_gzip(res: Response, req: Request, status: int, content_type: bytes, body: bytes) -> unit`

Convenience wrapper delegating full `body` to `res_bytes_auto_gzip_slice`.

- Unchecked: `delegates to res_bytes_auto_gzip_slice over full body`

### `res_html_auto_gzip(res: Response, req: Request, status: int, body: bytes) -> unit`

Emits `body` as `text/html; charset=utf-8` with negotiated reusable-scratch `gzip` compression
(skipping `< 512`-byte or incompressible payloads).

- Unchecked: `delegates text/html; charset=utf-8 payload to res_bytes_auto_gzip_slice`

### `res_bytes_slice(res: Response, status: int, content_type: bytes, body: bytes, off: int, length: int) -> unit`

Zero-copy writer emitting `body[off..off + length)` with arbitrary `content_type` (fast-pathing
`application/octet-stream`, `text/plain`, `application/json`, and `text/html; charset=utf-8`).

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `writes templated or formatted HTTP/1.1 response slice into Response.dst or socket`

### `res_jb(res: Response) -> std/json/builder::JsonBuilder`

Returns a reset `JsonBuilder` backed by the worker's reusable `64 KiB` JSON buffer with zero
heap allocations (safe across automatic `arena_scope` reclamation even if a huge payload grows
past `64 KiB`). Pair with `res_send_jb` or `res_send_jb_auto_gzip`.

- Returns `result.count == 0 and result.need_comma == 0 and result.depth == 0`

### `res_sb(res: Response) -> std/alloc/str_buf::StrBuf`

Returns a reset `StrBuf` backed by the worker's reusable `64 KiB` text/HTML buffer (ideal for
Pave `render_<view>_into` views) with zero heap allocations. Pair with `res_send_sb`.

- Returns `result.count == 0`

### `res_send_jb(res: Response, status: int, b: std/json/builder::JsonBuilder) -> unit`

Emits the JSON accumulated in `b` (typically obtained from `res_jb`) as `application/json` with
zero intermediate copies.

- Unchecked: `emits b.data[0..b.count) via res_json_slice`

### `res_send_jb_auto_gzip(res: Response, req: Request, status: int, b: std/json/builder::JsonBuilder) -> unit`

Emits the JSON accumulated in `b` as `application/json`, transparently compressing with the
worker's reusable `DeflateScratch` when `req` accepts `gzip` and `status == 200`.

- Unchecked: `emits b.data[0..b.count) with optional reusable-scratch gzip`

### `res_send_sb(res: Response, status: int, content_type: bytes, b: std/alloc/str_buf::StrBuf) -> unit`

Emits the bytes accumulated in `b` (typically obtained from `res_sb` and populated via a Pave
`render_<view>_into` view) with `content_type` and zero intermediate copies.

- Unchecked: `emits b.data[0..b.count) via res_bytes_slice`

### `res_send_envelope(res: Response, env: bytes) -> unit`

Serializes and emits a `std/http/server` response envelope (`ok_json`, `ok_html`, `see_other`,
`with_header`, or `ext/http/middleware::apply_server_middleware` output) honoring the connection's
keep-alive state.

- Unchecked: `bridges std/http/server envelopes into Response.dst or socket`

### `res_static_file(res: Response, req: Request, static_dir: bytes, rel_path: bytes) -> unit`

Serves a traversal-safe file from `static_dir/rel_path` fresh from disk with zero-copy kernel
`fs.sendfile` streaming (coalescing small `<= 16 KiB` assets into `tx_buf`) and automatic `.br`
then `.gz` content negotiation based on `Accept-Encoding`.

- Unchecked: `filesystem-backed traversal-safe static file streaming response`

### `res_hijack(res: Response) -> int`

Detaches the underlying client socket `fd` from `ext/http/app`'s HTTP/1.1 keep-alive loop (marking
`res.state = 2` so the event loop removes the slot via `pool_detach_slot` without closing `fd`) and
returns `res.cfd` for custom streaming protocols such as WebSockets or Server-Sent Events.

- Unchecked: `transfers raw TCP socket ownership out of ext/http/app event loop`

### `res_upgrade_sse(res: Response) -> int`

Writes the `HTTP/1.1 200 OK` `text/event-stream` (`Cache-Control: no-cache`, `Connection: keep-alive`,
`X-Accel-Buffering: no`) SSE response header directly onto `res.cfd`, hijacks the socket out of
`ext/http/app`'s event loop (`res.state = 2`), and returns the live socket `fd` (or `-1` on write
failure) ready for `ext/http/stream::sse_send` or `ext/pave/pubsub::pubsub_subscribe`.

- Unchecked: `writes SSE HTTP headers and hijacks live TCP socket`

### `res_slot(res: Response) -> int`

Returns the active `ext/http/server::ConnPool` slot index (`>= 0`) for the current HTTP client
connection, or `-1` when handling a detached/large-body request. Pair with `res_slot_token` and
`res_defer` to complete the response asynchronously from an external backend fd callback.

- Returns `result == res.slot`

### `res_slot_token(res: Response) -> int`

Returns the ABA-safe generation token (`>= 0`) for `res_slot(res)`, or `-1` when unavailable.

- Returns `result == res.slot_token`

### `res_defer(res: Response) -> unit`

Defers sending an HTTP response for the current request (`res.state = 3`), keeping the client
connection open and registered in `ConnPool` without emitting a `404` or closing the socket. The
caller is responsible for completing the response asynchronously via
`ext/http/server::pool_write_slot_response(pool, slot, token, ...)` once a watched backend fd
(PostgreSQL, Redis, Kafka, NATS, or upstream HTTP socket) becomes ready.

- Returns `res.state == 3`

### `app_worker_run_with_io(pool: ext/http/server::ConnPool, own_lfd: bool, stop_flag: std/async/atomic::AtomicI64, handler: AppHandler, on_ext_fd: AppExtFdHandler, on_tick: AppTickHandler) -> int`

Runs the full `ext/http/app` HTTP/1.1 event loop over a caller-configured `ConnPool` (including
RFC 9110 `Date` caching, `Expect: 100-continue`, `501` on unknown methods, pipelining, large-body
handling, and automatic per-request `arena_scope`), dispatching any watched external backend fd
event (`tag <= -100` registered via `ext/http/server::pool_watch_fd`) to `on_ext_fd(tag, revents)`
and invoking `on_tick()` after each ready-event batch to flush pipelined backend writes.

- Unchecked: `long-running HTTP/1.1 + external-fd multiplexed event loop`

### `app_worker_run(host: bytes, port: int, lfd0: int, sig_fd: int, worker_id: int, use_uring: bool, stop_flag: std/async/atomic::AtomicI64, handler: AppHandler) -> int`

Runs a single high-concurrency `ConnPool` (`epoll`/`kqueue`/`io_uring`) worker loop invoking
`handler(req, res)` inside an automatic per-request `arena_scope` until `stop_flag` becomes
non-zero or a termination signal arrives on `sig_fd`. Useful for servers that initialize
per-worker mutable resources (e.g. a per-thread database connection) before entering the loop.

- Unchecked: `long-running multi-core HTTP/1.1 event loop worker`

### `serve_app_listener(host: bytes, lfd0: int, port: int, workers: int, use_uring: bool, handler: AppHandler) -> int`

Multi-core HTTP/1.1 server entrypoint taking an already-bound `SO_REUSEPORT` listener `(lfd0, port)`
(e.g. from `ext/http/server::bind_reuseport(host, 0)` so callers can log the bound ephemeral port
before serving). Installs graceful `SIGINT`/`SIGTERM` handling, spawns `workers` OS threads
(clamped to `1..=64`; `<= 0` auto-detects CPU cores), and serves `handler(req, res)` across all
cores with automatic per-request `arena_scope` reclamation. Does not close `lfd0`.

- Unchecked: `long-running multi-core HTTP/1.1 server entrypoint over caller-owned listener`

### `serve_app(host: bytes, port: int, workers: int, use_uring: bool, handler: AppHandler) -> int`

One-call multi-core HTTP/1.1 server entrypoint: binds `host:port` with `SO_REUSEPORT`, installs
graceful `SIGINT`/`SIGTERM` handling, spawns `workers` OS threads (clamped to `1..=64`; `<= 0`
auto-detects CPU cores via `ext/http/server::default_worker_count`), and serves `handler(req, res)`
across all cores with pipelining, `epoll`/`kqueue`/`io_uring`, reusable `4 MiB` large-request
buffers, and automatic per-request `arena_scope` reclamation. Returns `0` on clean shutdown or
`1` on bind failure.

- Unchecked: `long-running multi-core HTTP/1.1 server entrypoint`

### `app_worker_run_timed(host: bytes, port: int, lfd0: int, sig_fd: int, worker_id: int, use_uring: bool, idle_timeout_ms: int, stop_flag: std/async/atomic::AtomicI64, handler: AppHandler) -> int`

Like `app_worker_run`, with optional per-connection idle/slow-client timeout enforcement backed by
`ext/http/timer::TimerHeap`. When `idle_timeout_ms > 0`, accepted connections with no I/O activity
for `idle_timeout_ms` milliseconds are evicted automatically via ABA-safe `(slot, token)` checks.
When `idle_timeout_ms <= 0`, zero timer storage is allocated.

- Unchecked: `long-running multi-core HTTP/1.1 worker with TimerHeap idle timeout enforcement`

### `serve_app_listener_with_timeouts(host: bytes, lfd0: int, port: int, workers: int, use_uring: bool, idle_timeout_ms: int, handler: AppHandler) -> int`

Like `serve_app_listener`, configuring per-connection idle timeout enforcement (`idle_timeout_ms`
in milliseconds; `<= 0` disables idle eviction).

- Unchecked: `long-running multi-core HTTP/1.1 server entrypoint with idle timeouts over caller-owned listener`

### `serve_app_with_timeouts(host: bytes, port: int, workers: int, use_uring: bool, idle_timeout_ms: int, handler: AppHandler) -> int`

One-call multi-core HTTP/1.1 server entrypoint with per-connection idle/slow-client timeout
enforcement (`idle_timeout_ms` in milliseconds; `<= 0` disables idle eviction).

- Unchecked: `long-running multi-core HTTP/1.1 server entrypoint with idle timeouts`
