# ext/browser

Zero-dependency browser WebAssembly runtime micro-kernel, typed JS handle FFI (`ext/browser/js`),
pure-Terrane Z3-verified DOM & device APIs (`ext/browser/dom`, `ext/browser/device`), and PWA
manifest/Service Worker emitters (`ext/browser/pwa`) for running Z3-verified Terrane (`Only: alloc`
and `Only: alloc, dom`) `.wasm` modules directly in the browser — usable standalone with any HTTP
server or wired directly into **Pave** (`ext/pave`).

Modules:
- `ext/browser/bridge` — minimal `window.TerraneWasm` Wasm loader, 17-op generic `js.*` handle
  micro-kernel (`js.get`/`js.set`/`js.call`/`js.new`/`js.fn`/`js.drop` + direct raw `bytes`
  transfer), `__indirect_function_table` closure dispatcher, and prototype-free `opts.js` interop.
- `ext/browser/js` — typed Z3-verified JS handle FFI (`JsHandler`, handle constants `JS_GLOBAL`..
  `JS_STATE`, `call0..3`, `new0..2`, `then_cb`, `on_event`, direct raw `Uint8Array` transfer, and
  explicit `drop` handle reclamation).
- `ext/browser/dom` — pure-Terrane Z3-verified browser DOM manipulation, Pave OOB/SSE/delegated
  event handling, `fetch`, timers, and capability-scoped bidirectional JS interop (`js_call`,
  `js_call_i64`, `js_call_cb`) lowered directly over `ext/browser/js`.
- `ext/browser/pwa` — W3C Web App Manifest & Service Worker builders, PWA `<head>` tags, and the
  tiny `window.TerraneDevice` options/install-event shim (~261 B).
- `ext/browser/device` — pure-Terrane Z3-verified browser PWA, Files API (both direct raw `bytes`
  and base64-compatible), Camera & Microphone (`getUserMedia`), Web Notifications, Clipboard,
  WebSockets (text + raw binary), and 1:1 WebRTC (`RTCPeerConnection`) lowered over `ext/browser/js`.
- `ext/browser/storage` — `localStorage`/`sessionStorage`, IndexedDB, Origin Private File System
  (OPFS, raw `bytes`), window `Cache` API, `BroadcastChannel`, and Web Locks.
- `ext/browser/graphics` — Canvas 2D (including zero-base64 RGBA `ImageData`), `OffscreenCanvas`,
  WebGL / WebGL2, WebGPU, Fullscreen API, Picture-in-Picture, and Screen Wake Lock.
- `ext/browser/media` — WebAudio (`AudioContext` + `AudioWorklet`), Web Speech (TTS/STT),
  `getDisplayMedia` screen sharing, `enumerateDevices` camera/mic switching, `MediaRecorder`
  (raw `bytes` chunks), and WebCodecs (`VideoEncoder`/`VideoDecoder`/`AudioEncoder`/`AudioDecoder`).
- `ext/browser/net` — streaming `fetch` + `AbortController` + `sendBeacon`, multi-peer text & binary
  WebSockets, WebRTC DataChannels, WebTransport, Web Push (`PushManager`) & Background Sync, and
  Web Workers / `SharedWorker`.
- `ext/browser/ux` — Keyboard/Pointer/Touch/Drag-and-Drop events, `ResizeObserver`/
  `IntersectionObserver`/`MutationObserver`, `matchMedia`, focus/layout (`getBoundingClientRect`),
  cancellable timers (`setTimeout`/`setInterval`/`requestAnimationFrame`), Web Share, App Badging,
  Vibration, Page Visibility, `popstate`/History, online/offline, Gamepad, and DeviceMotion/Orientation.
- `ext/browser/sec` — WebCrypto (`crypto.getRandomValues` + `crypto.subtle` digest/HMAC/AES-GCM),
  WebAuthn/Passkeys (`navigator.credentials`), Geolocation, Permissions API, WebBluetooth, WebUSB,
  WebSerial, WebHID, WebMIDI, and WebNFC.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- Place browser Wasm modules under `client/<name>.trn.v.md` with `Only: alloc, dom`, export `init() -> int`, and embed in Pave views via `@wasm('<name>')` — zero npm or bundler needed.
- Always release raw JS handles created via `ext/browser/js` using `js::drop(h)` (or `*_drop` helpers) so the browser handle table stays bounded; use `dom::js_call` with explicit `opts.js` allowlists instead of arbitrary eval.
