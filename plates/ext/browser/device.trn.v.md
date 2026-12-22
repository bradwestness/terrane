# ext/browser/device

Typed, Z3-verified browser PWA, Files API, Camera & Microphone (`getUserMedia`), Web Notifications,
Clipboard, browser WebSocket, and 1:1 WebRTC (`RTCPeerConnection`) hooks for browser Terrane
(`Only: alloc, dom`) modules paired with `window.TerraneDevice.createBridge()`.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `register_sw(sw_url: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Registers Service Worker `sw_url` and invokes `cb("ok")` or `cb("err:...")` / `cb("unsupported")`.

### `pwa_install(cb: ext/browser/dom::JsCallback) -> bytes`

Triggers the captured PWA `beforeinstallprompt` install sheet and reports outcome to `cb`.

### `notify_request(cb: ext/browser/dom::JsCallback) -> bytes`

Requests browser Web Notifications permission (`"granted"`, `"denied"`, `"default"`, `"unsupported"`).

### `notify_send(title: bytes, body: bytes, tag: bytes) -> bytes`

Displays a Web Notification via the active Service Worker or `Notification` API.

### `clipboard_write(text: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Writes `text` to the system clipboard and delivers `"ok"` or `"err"` to `cb`.

### `clipboard_read(cb: ext/browser/dom::JsCallback) -> bytes`

Reads text from the system clipboard and delivers it to `cb`.

### `file_pick(accept: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Opens the browser File System Access picker (with `<input type="file">` fallback) and delivers
`"ok|<name>|<mime>|<size>|<base64>"`, `"cancel"`, or `"err:..."` to `cb`.

### `file_save(name: bytes, mime: bytes, b64: bytes) -> bytes`

Decodes `b64` and triggers a browser file download/save for `(name, mime)`.

### `media_start(local_sel: bytes, video: bool, audio: bool, cb: ext/browser/dom::JsCallback) -> bytes`

Requests local camera/microphone access via `navigator.mediaDevices.getUserMedia`, attaches the
stream to `<video>` matching `local_sel`, and delivers `"ok|cam=<0|1>|mic=<0|1>"` or `"err:..."`.

### `media_stop() -> bytes`

Stops all active local camera/microphone tracks and clears the local video preview.

### `media_toggle_mic() -> bytes`

Toggles local microphone mute state (`"1"` active, `"0"` muted, `"-1"` unavailable).

### `media_toggle_cam() -> bytes`

Toggles local camera state (`"1"` active, `"0"` paused, `"-1"` unavailable).

### `ws_connect(path_or_url: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Opens a browser WebSocket (`ws://` or auto-upgraded `wss://` on HTTPS pages) and delivers
`"open"`, `"msg|<data>"`, `"close"`, and `"err"` events to `cb`.

### `ws_send(msg: bytes) -> bytes`

Sends UTF-8 text `msg` on the active browser WebSocket (`"1"` sent, `"0"` not open).

### `ws_close() -> bytes`

Closes the active browser WebSocket.

### `rtc_init(remote_sel: bytes, ice_url: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Initializes a 1:1 `RTCPeerConnection`, binds remote media tracks to `remote_sel`, and delivers
`"ice|<json>"`, `"track"`, and `"state|<connectionState>"` events to `cb`.

### `rtc_create_offer(cb: ext/browser/dom::JsCallback) -> bytes`

Creates a WebRTC SDP offer, sets local description, and delivers `"offer|<sdp>"` to `cb`.

### `rtc_handle_offer(sdp: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Applies a remote WebRTC SDP offer, creates an answer, and delivers `"answer|<sdp>"` to `cb`.

### `rtc_handle_answer(sdp: bytes, cb: ext/browser/dom::JsCallback) -> bytes`

Applies a remote WebRTC SDP answer and flushes queued ICE candidates, delivering `"ok"` to `cb`.

### `rtc_add_ice(cand_json: bytes) -> bytes`

Adds (or queues until remote description is set) a JSON-encoded remote ICE candidate.

### `rtc_hangup() -> bytes`

Closes the active `RTCPeerConnection` and clears the remote video element.

### `location_url(path_and_query: bytes) -> bytes`

Returns the current browser origin concatenated with `path_and_query` (or `location.href` when empty).
