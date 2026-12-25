# ext/http/stream

Z3-verified streaming HTTP/1.1 request/response bodies, Server-Sent Events (SSE) server & client,
and RFC 7578 `multipart/form-data` upload parser (`stream_read_headers`, `stream_req_next_chunk`,
`stream_req_leftover`, `stream_resp_begin_chunked`, `stream_resp_begin_fixed`, `stream_resp_write`,
`stream_resp_finish`, `sse_format_event`, `sse_format_comment`, `sse_parse_next`, `sse_begin`,
`sse_send`, `sse_send_comment`, `sse_client_open`, `sse_client_next`, `sse_client_close`,
`multipart_boundary`, `multipart_next_part`).

## Permissions
- Only: `alloc, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Use `sse_begin` / `sse_send` / `sse_send_comment` after `ext/http/app::res_upgrade_sse(res)` for live SSE streams, or `ext/pave/pubsub` for multi-subscriber topic fan-out.
- For `multipart/form-data` parsing inside Pave/HTTP handlers, prefer `ext/pave/forms::multipart_next` or `multipart_next_part` (zero-copy).

## Behavior

### `sse_format_event(event_name: bytes, data: bytes, id: bytes, retry_ms: int) -> bytes`

Formats a WHATWG Server-Sent Event frame (`event:`, multi-line `data:`, `id:`, `retry:`, `\n\n`),
stripping CR/LF characters from `event_name` and `id` to prevent SSE frame injection.

- Returns `len(result) >= 2`

### `sse_format_comment(comment: bytes) -> bytes`

Formats an SSE heartbeat/keep-alive comment line (`:<comment>\n\n`), stripping embedded CR/LF.

- Returns `len(result) >= 3`

### `sse_parse_next(raw: bytes, off: int) -> SseEvent`

Parses the next complete SSE event block starting at `off` in `raw` (terminated by `\n\n` or
`\r\n\r\n`), joining multiple `data:` lines with `\n` and setting `need_more = true` when
incomplete or `eof = true` when `off >= len(raw)`.

### `multipart_boundary(content_type: bytes) -> bytes`

Extracts the RFC 7578 `boundary` parameter (quoted or unquoted) from a `Content-Type` header
value, or returns empty bytes if absent or malformed.

### `multipart_next_part(body: bytes, boundary: bytes, off: int) -> MultipartPart`

Iterates RFC 7578 `multipart/form-data` parts starting at `off`, returning `name`, `filename`,
`content_type`, raw `data` bytes, and `next_off` (or `eof = true` at the closing `--boundary--`).

### `stream_read_headers(cfd: int, leftover: bytes) -> StreamReq`

Reads ONLY the HTTP/1.1 request line and headers (up to 64 KB) from `cfd` starting with
`leftover`, without buffering the request body. Supports arbitrary 64-bit `Content-Length` and
`Transfer-Encoding: chunked` request streams.

### `stream_req_next_chunk(req: StreamReq, max_chunk: int) -> StreamChunk`

Reads the next bounded chunk (up to `max_chunk`, clamped to `1..=262144` bytes) from a streaming
HTTP/1.1 request body (`Content-Length` or `Transfer-Encoding: chunked`) without buffering the full
payload in RAM. Sets `eof = true` and `req.done = true` once the body completes.

### `stream_req_leftover(req: StreamReq) -> bytes`

Returns any unread trailing bytes buffered after a completed streaming HTTP/1.1 request for
keep-alive reuse.

### `stream_resp_begin_chunked(cfd: int, status: int, content_type: bytes, extra_headers: bytes, keep_alive: bool) -> StreamResp`

Writes HTTP/1.1 response headers with `Transfer-Encoding: chunked` to `cfd` and returns a
`StreamResp` handle for incremental chunk writing.

### `stream_resp_begin_fixed(cfd: int, status: int, content_type: bytes, content_length: int, extra_headers: bytes, keep_alive: bool) -> StreamResp`

Writes HTTP/1.1 response headers with an explicit `Content-Length` to `cfd` and returns a
`StreamResp` handle for fixed-length incremental streaming.

### `stream_resp_write(sr: StreamResp, chunk: bytes) -> bool`

Writes one payload chunk to `sr` (framed as `<hex>\r\n<chunk>\r\n` in chunked mode or raw bytes
in fixed-length mode).

### `stream_resp_finish(sr: StreamResp) -> bool`

Finalizes `sr` (emitting the terminating `0\r\n\r\n` chunk in chunked mode).

### `sse_begin(cfd: int, extra_headers: bytes) -> StreamResp`

Starts an HTTP/1.1 `200 OK` Server-Sent Events stream (`text/event-stream; charset=utf-8`,
`Cache-Control: no-cache`, `X-Accel-Buffering: no`, `Transfer-Encoding: chunked`) on `cfd`.

### `sse_send(sr: StreamResp, event_name: bytes, data: bytes, id: bytes, retry_ms: int) -> bool`

Formats and immediately flushes one SSE event chunk on `sr`.

### `sse_send_comment(sr: StreamResp, comment: bytes) -> bool`

Formats and immediately flushes one SSE heartbeat comment chunk on `sr`.

### `sse_client_open(host: bytes, port: int, path: bytes, extra_headers: bytes, connect_ms: int, io_ms: int) -> SseClient`

Opens a cleartext HTTP/1.1 SSE client connection to `(host, port, path)` sending
`Accept: text/event-stream` and reading the `200 OK` response head.

### `sse_client_next(sc: SseClient) -> SseEvent`

Reads from `sc` until the next complete SSE event arrives (handling `Transfer-Encoding: chunked`
or identity framing transparently), returning `eof = true` on clean server close.

### `sse_client_close(sc: SseClient) -> unit`

Closes the underlying TCP socket of `sc`.
