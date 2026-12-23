# ext/browser/dom

Pure-Terrane, Z3-verified browser DOM manipulation, Pave OOB/SSE/delegated event handling,
`fetch`, timers, and capability-scoped bidirectional JavaScript interop (`EventHandler`,
`FetchHandler`, `TimerHandler`, `FrameHandler`, `JsCallback`, `js_call`, `js_call_i64`,
`js_call_cb`) lowered directly over the generic `js.*` handle micro-kernel (`ext/browser/js`).

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `set_text(sel: bytes, txt: bytes) -> unit`

Sets `textContent` on the first element matching CSS selector `sel` (XSS-safe plain text).

### `set_html(sel: bytes, html: bytes) -> unit`

Sets `innerHTML` on the first element matching CSS selector `sel`.

### `swap(sel: bytes, mode: bytes, html: bytes) -> unit`

Performs a HATEOAS DOM swap on `sel` using `mode` (`"innerHTML"`, `"outerHTML"`, `"beforeend"`,
`"afterbegin"`, `"beforebegin"`, `"afterend"`, `"delete"`, or `"none"`), applying any
`[pave-swap-oob]` out-of-band fragments and refreshing `[pave-sse]` subscriptions.

### `scan_sse() -> unit`

Scans the document for `[pave-sse]` and `[pave-sse-swap]` declarative Server-Sent Event targets
and wires them onto the shared `EventSource` registry.

- Unchecked: `browser DOM SSE host FFI`

### `set_attr(sel: bytes, name: bytes, val: bytes) -> unit`

Sets attribute `name` to `val` on the first element matching `sel`.

### `get_attr(sel: bytes, name: bytes) -> bytes`

Returns the value of attribute `name` on `sel`, or empty bytes if absent.

### `get_value(sel: bytes) -> bytes`

Returns the `.value` of an input/select/textarea matching `sel` (or URL-encoded form data for `<form>`).

### `set_value(sel: bytes, val: bytes) -> unit`

Sets `.value` on the input/select/textarea matching `sel`.

### `add_class(sel: bytes, cls: bytes) -> unit`

Adds CSS class `cls` to the first element matching `sel`.

### `remove_class(sel: bytes, cls: bytes) -> unit`

Removes CSS class `cls` from the first element matching `sel`.

### `on(sel: bytes, event: bytes, cb: EventHandler) -> unit`

Attaches Terrane closure `cb` to DOM `event` on `sel` (or delegated `document` matching when `sel`
starts with `"delegate:"`).

### `on_sse(url: bytes, event: bytes, cb: EventHandler) -> unit`

Subscribes closure `cb` to Server-Sent Event `event` on `url` (sharing one `EventSource` per URL).

### `fetch(method: bytes, url: bytes, body: bytes, cb: FetchHandler) -> unit`

Performs an asynchronous browser `fetch` and delivers `(status_code, response_body)` to closure `cb`.

### `push_url(url: bytes) -> unit`

Pushes `url` onto browser session history via `history.pushState`.

### `set_timeout(ms: int, cb: TimerHandler) -> unit`

Schedules Terrane closure `cb` to run after `ms` milliseconds (`>= 0`).

### `raf(cb: FrameHandler) -> unit`

Schedules Terrane closure `cb(timestamp_ms)` on the next browser `requestAnimationFrame`.

### `log(msg: bytes) -> unit`

Writes `msg` to the browser developer console (`console.log`).

### `js_call(fn_name: bytes, arg: bytes) -> bytes`

Calls explicitly capability-granted JavaScript function `js[fn_name](arg)` and returns its UTF-8
(or raw `Uint8Array`) result.

### `js_call_i64(fn_name: bytes, a: int, b: int) -> int`

Calls explicitly capability-granted JavaScript function `js[fn_name](a, b)` and returns its integer result.

### `js_call_cb(fn_name: bytes, arg: bytes, cb: JsCallback) -> bytes`

Calls explicitly capability-granted JavaScript function `js[fn_name](arg, invokeCb)`, passing live
Terrane closure `cb` so JavaScript can invoke Terrane synchronously or asynchronously and receive
its returned UTF-8 string.
