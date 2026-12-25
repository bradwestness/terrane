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
- Wasm size: <= 40 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- Primary browser DOM & HATEOAS API (`set_text`, `swap`/`swap_ex` with keyed focus-preserving `morph` and View Transitions, `on`/`on_delegate`, `on_sse`, `fetch`, `fetch_pave`, `raf`). Keep non-Pave apps small by calling `on` rather than `on_delegate`.

## Behavior

### `set_text(sel: bytes, txt: bytes) -> unit`

Sets `textContent` on the first element matching CSS selector `sel` (XSS-safe plain text).

### `set_html(sel: bytes, html: bytes) -> unit`

Sets `innerHTML` on the first element matching CSS selector `sel`.

### `swap(sel: bytes, mode: bytes, html: bytes) -> unit`

Performs a HATEOAS DOM swap on `sel` using `mode` (`"innerHTML"`, `"outerHTML"`, `"morph"`,
`"morph:innerHTML"`, `"morph:outerHTML"`, `"beforeend"`, `"afterbegin"`, `"beforebegin"`,
`"afterend"`, `"delete"`, or `"none"`, optionally suffixed with `" transition:true"`), applying
`[pave-swap-oob]` out-of-band fragments and refreshing `[pave-sse]` subscriptions.

### `swap_ex(sel: bytes, mode: bytes, html: bytes, transition: bool) -> unit`

Performs a HATEOAS DOM swap or in-place DOM morph on `sel` using `mode`, wrapping DOM mutations in
`document.startViewTransition` when `transition` is `true` (or `mode` includes `"transition:true"`)
and supported by the browser. When `sel` is `"body"` and `html` is a full HTML document, updates
`document.title` and extracts `<body>` content before swapping.

- Unchecked: `browser DOM swap/morph/ViewTransition host FFI`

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

Attaches Terrane closure `cb` to DOM `event` on `sel`.

### `on_delegate(sel: bytes, event: bytes, cb: EventHandler) -> unit`

Attaches delegated Pave HATEOAS listener `cb` on `document` for elements matching CSS selector `sel`,
handling `pave-confirm`, `pave-boost`, `pave-indicator`, in-flight double-submit prevention,
`pave-trigger` debounce, and `FormData` multipart uploads.

- Unchecked: `browser delegated Pave event listener host FFI`

### `on_popstate(cb: EventHandler) -> unit`

Attaches Terrane closure `cb` to `window` `popstate` history navigation events, delivering a Pave
history-restore packet (`flags = "H"`).

- Unchecked: `browser window popstate host FFI`

### `on_sse(url: bytes, event: bytes, cb: EventHandler) -> unit`

Subscribes closure `cb` to Server-Sent Event `event` on `url` (sharing one `EventSource` per URL).

### `fetch(method: bytes, url: bytes, body: bytes, cb: FetchHandler) -> unit`

Performs an asynchronous browser `fetch` and delivers `(status_code, response_body)` to closure `cb`.

### `fetch_pave(method: bytes, url: bytes, body: bytes, target: bytes, req_id: bytes, flags: bytes, trigger_id: bytes, cb: PaveFetchHandler) -> unit`

Performs an asynchronous Pave HATEOAS `fetch` forwarding `Pave-Request`, `Pave-Boosted`,
`Pave-History-Restore-Request`, `Pave-Target`, `Pave-Trigger`, and `Pave-Current-Url` headers
(plus automatic `X-CSRF-Token` injection from `<meta name="csrf-token">` on mutating methods) and
native `FormData` multipart uploads when flagged, clearing in-flight `pave-indicator` / disabled
controls and `pave-reset` forms on settlement, and delivering `(status_code, response_body,
response_headers_packet)` to closure `cb`.

- Unchecked: `browser Pave fetch + FormData + header extraction host FFI`

### `dispatch_trigger(header_val: bytes) -> unit`

Dispatches `CustomEvent`(s) on `document` from a `Pave-Trigger` response header (supporting both
comma-separated event names and JSON `{"eventName": detail}` objects).

- Unchecked: `browser CustomEvent dispatch host FFI`

### `navigate(url: bytes) -> unit`

Navigates the browser window by assigning `location.href = url`.

- Unchecked: `browser location navigation host FFI`

### `reload() -> unit`

Reloads the current browser document via `location.reload()`.

- Unchecked: `browser location reload host FFI`

### `push_url(url: bytes) -> unit`

Pushes `url` onto browser session history via `history.pushState`.

### `push_history(url: bytes, target: bytes, swap: bytes) -> unit`

Pushes `{ pave: true, url, target, swap }` onto browser session history via `history.pushState` so
`popstate` can restore the swapped fragment or document.

- Unchecked: `browser history.pushState host FFI`

### `init_history_state() -> unit`

Seeds the initial `{ pave: true, url, target: "body", swap: "innerHTML" }` history state via
`history.replaceState` when `history.state` is absent.

- Unchecked: `browser history.replaceState host FFI`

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
