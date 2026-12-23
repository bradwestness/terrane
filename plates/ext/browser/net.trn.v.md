# ext/browser/net

Pure-Terrane, Z3-verified browser networking, realtime transport, and worker APIs (`Only: alloc, dom`)
lowered over `ext/browser/js`: streaming `fetch` + `AbortController` + `sendBeacon`, handle-based
multi-peer text & binary WebSockets, WebRTC DataChannels, WebTransport, Web Push (`PushManager`) &
Background Sync (`SyncManager`), and Web Workers / `SharedWorker`.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `abort_controller_new() -> int`
Constructs a fresh `new AbortController()` handle (`0` if unsupported).
- Unchecked: `browser AbortController host FFI`

### `abort_cancel(ctrl: int) -> unit`
Triggers `ctrl.abort()` and drops handle `ctrl`.
- Unchecked: `browser AbortController host FFI`

### `fetch_ex(method: bytes, url: bytes, headers_json: bytes, body: bytes, abort_ctrl: int, on_done: FetchBytesCallback) -> bool`
Executes `fetch(url, { method, headers, body, signal })` with optional `AbortController` handle
and raw `bytes` body, delivering `(http_status, raw_response_bytes)` to `on_done`.
- Unchecked: `browser Fetch API host FFI`

### `fetch_stream(url: bytes, abort_ctrl: int, on_chunk: ext/browser/js::BytesCallback, on_done: ext/browser/js::TextCallback) -> bool`
Streams `fetch(url)` response chunks directly from `response.body.getReader()` as raw `bytes`
to `on_chunk`, then invokes `on_done("ok")` or `on_done("err")`.
- Unchecked: `browser Streaming Fetch host FFI`

### `send_beacon(url: bytes, data: bytes) -> bool`
Sends raw `data` asynchronously via `navigator.sendBeacon(url, Uint8Array(data))`.
- Unchecked: `browser Beacon API host FFI`

### `ws_open(url: bytes) -> int`
Opens a handle-based `WebSocket(url)` configured with `binaryType = "arraybuffer"` (supporting
unlimited concurrent multi-peer sockets).
- Unchecked: `browser WebSocket host FFI`

### `ws_on_open(ws: int, cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("open")` to the WebSocket `open` event.
- Unchecked: `browser WebSocket host FFI`

### `ws_on_message(ws: int, on_text: ext/browser/js::TextCallback, on_bytes: ext/browser/js::BytesCallback) -> unit`
Subscribes to WebSocket messages, routing binary `ArrayBuffer`/`Uint8Array` frames directly to
`on_bytes` (zero base64) and text frames to `on_text`.
- Unchecked: `browser WebSocket host FFI`

### `ws_on_close(ws: int, cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("close")` to the WebSocket `close` event.
- Unchecked: `browser WebSocket host FFI`

### `ws_send_text(ws: int, msg: bytes) -> bool`
Sends UTF-8 text `msg` on WebSocket handle `ws` (`false` if not open).
- Unchecked: `browser WebSocket host FFI`

### `ws_send_bin(ws: int, data: bytes) -> bool`
Sends raw binary `data` as a `Uint8Array` on WebSocket handle `ws` (`false` if not open).
- Unchecked: `browser WebSocket host FFI`

### `ws_ready_state(ws: int) -> int`
Returns `ws.readyState` (`0` connecting, `1` open, `2` closing, `3` closed).
- Unchecked: `browser WebSocket host FFI`

### `ws_shutdown(ws: int) -> unit`
Closes WebSocket handle `ws` and drops its JS handle.
- Unchecked: `browser WebSocket host FFI`

### `rtc_create_dc(pc: int, label: bytes, ordered: bool) -> int`
Creates an `RTCDataChannel` on `RTCPeerConnection` handle `pc` with `binaryType = "arraybuffer"`.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `rtc_on_dc(pc: int, cb: ext/browser/js::HandleCallback) -> unit`
Subscribes `cb` to incoming remote `datachannel` events on `RTCPeerConnection` handle `pc`,
delivering the retained `RTCDataChannel` handle.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `dc_on_open(dc: int, cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("open")` to the `RTCDataChannel` `open` event.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `dc_on_message(dc: int, on_text: ext/browser/js::TextCallback, on_bytes: ext/browser/js::BytesCallback) -> unit`
Subscribes to `RTCDataChannel` messages, routing binary frames to `on_bytes` and text frames to `on_text`.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `dc_send_text(dc: int, msg: bytes) -> bool`
Sends UTF-8 text `msg` on `RTCDataChannel` handle `dc`.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `dc_send_bytes(dc: int, data: bytes) -> bool`
Sends raw binary `data` on `RTCDataChannel` handle `dc`.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `dc_close(dc: int) -> unit`
Closes `RTCDataChannel` handle `dc` and drops its handle.
- Unchecked: `browser WebRTC DataChannel host FFI`

### `webtransport_supported() -> bool`
Returns `true` iff `WebTransport` is available on `globalThis`.
- Unchecked: `browser WebTransport host FFI`

### `webtransport_open(url: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Constructs `new WebTransport(url)`, awaits `wt.ready`, and delivers the retained `WebTransport`
handle (or `0` on failure) to `cb`.
- Unchecked: `browser WebTransport host FFI`

### `webtransport_send_datagram(wt: int, data: bytes, cb: ext/browser/js::TextCallback) -> bool`
Writes a raw binary datagram to `wt.datagrams.writable` and releases the writer lock.
- Unchecked: `browser WebTransport host FFI`

### `webtransport_close(wt: int) -> unit`
Closes `WebTransport` handle `wt` and drops it.
- Unchecked: `browser WebTransport host FFI`

### `push_subscribe(vapid_key: bytes, cb: ext/browser/js::TextCallback) -> bool`
Subscribes to Web Push via `navigator.serviceWorker.ready` -> `pushManager.subscribe(...)` and
delivers the JSON-serialized `PushSubscription` (or `""` on failure) to `cb`.
- Unchecked: `browser Web Push host FFI`

### `push_get_subscription(cb: ext/browser/js::TextCallback) -> bool`
Retrieves the active `PushSubscription` JSON (or `""`) via `pushManager.getSubscription()`.
- Unchecked: `browser Web Push host FFI`

### `bg_sync_register(tag: bytes, cb: ext/browser/js::TextCallback) -> bool`
Registers a Background Sync `tag` via `navigator.serviceWorker.ready` -> `reg.sync.register(tag)`.
- Unchecked: `browser Background Sync host FFI`

### `worker_new(script_url: bytes, is_module: bool) -> int`
Spawns a dedicated `new Worker(script_url, { type })` and returns its live handle (`0` if unsupported).
- Unchecked: `browser Web Worker host FFI`

### `worker_post_text(w: int, msg: bytes) -> bool`
Posts UTF-8 text `msg` to a `Worker` or `SharedWorker` port handle `w`.
- Unchecked: `browser Web Worker host FFI`

### `worker_post_bytes(w: int, data: bytes) -> bool`
Posts raw binary `Uint8Array(data)` to a `Worker` or `SharedWorker` port handle `w`.
- Unchecked: `browser Web Worker host FFI`

### `worker_on_message(w: int, on_text: ext/browser/js::TextCallback, on_bytes: ext/browser/js::BytesCallback) -> unit`
Subscribes to messages from a `Worker` or `SharedWorker` port handle `w`.
- Unchecked: `browser Web Worker host FFI`

### `worker_terminate(w: int) -> unit`
Terminates dedicated `Worker` handle `w` and drops it.
- Unchecked: `browser Web Worker host FFI`

### `shared_worker_new(script_url: bytes) -> int`
Connects to `new SharedWorker(script_url)`, calls `port.start()`, and returns the live `MessagePort`
handle compatible with `worker_post_text`, `worker_post_bytes`, and `worker_on_message`.
- Unchecked: `browser SharedWorker host FFI`

### `shared_worker_close(port: int) -> unit`
Closes a `SharedWorker` `MessagePort` handle and drops it.
- Unchecked: `browser SharedWorker host FFI`
