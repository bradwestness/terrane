# ext/browser

Zero-dependency browser WebAssembly runtime bridge, typed DOM & closure interop primitives,
and opt-in PWA / browser hardware & device hooks for running Z3-verified Terrane (`Only: alloc`
and `Only: alloc, dom`) `.wasm` modules directly in the browser — usable standalone with any HTTP
server or wired directly into **Pave** (`ext/pave`).

Modules:
- `ext/browser/bridge` — compact `window.TerraneWasm` Wasm loader, `dom.*` host runtime,
  `__indirect_function_table` closure dispatcher, and capability-scoped `opts.js` interop.
- `ext/browser/dom` — typed Z3-verified browser DOM manipulation, closure event/SSE/fetch/timer
  listeners, and bidirectional JS interop (`js_call`, `js_call_i64`, `js_call_cb`).
- `ext/browser/pwa` — W3C Web App Manifest & Service Worker builders, PWA `<head>` tags, and the
  opt-in `window.TerraneDevice` capability bridge (Files API, Camera & Microphone `getUserMedia`,
  Web Notifications, Clipboard, browser WebSockets, and 1:1 WebRTC `RTCPeerConnection`).
- `ext/browser/device` — typed Z3-verified browser Terrane (`Only: alloc, dom`) hooks backed by
  `window.TerraneDevice.createBridge()`.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/html` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked
