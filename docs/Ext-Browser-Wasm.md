# Browser Wasm & Web Platform APIs (`ext/browser`)

`plates/ext/browser/` compiles Terrane modules directly to compact browser **WebAssembly** with zero npm, bundler, or third-party JS dependencies. Every browser module declares `Only: alloc, dom` (or pure `Only: alloc` for stateless compute), compiles automatically when placed under `client/*.trn.v.md`, and boots via a tiny JS handle microkernel (`ext/browser/bridge`) that maps Wasm calls directly onto Web Platform APIs.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/browser/bridge` | `alloc` | Server-side helper emitting `TerraneWasm.load` boot JS (`bridge_js`, `boot_module_js`, `bridge_script_tag`) plus canonical zero-FOUC theme bootstrap (`theme_init_script`, `theme_init_csp_hash`) |
| `ext/browser/js` | `alloc, dom` | Low-level JS handle microkernel (`str`, `num`, `obj`, `arr`, `get`, `set`, `call0..6`, `new0..2`, `fn_wrap`, `then_ok`, `on_event`, `drop`, `retain`, `json_parse`, `json_stringify`) |
| `ext/browser/dom` | `alloc, dom` | DOM manipulation, keyed focus-preserving `morph` (`swap`, `swap_ex` with View Transitions), event delegation (`on`, `on_delegate`), `on_sse`, `fetch`, `fetch_pave`, History API, timers, `raf`, and explicit `js_call` hooks |
| `ext/browser/net` | `alloc, dom` | `AbortController`, streaming `fetch_ex`/`fetch_stream`, `send_beacon`, WebSockets (`ws_open`/`ws_send_text`/`ws_send_bin`), WebRTC DataChannels (`rtc_create_dc`), WebTransport, Push, Background Sync, Web Workers & SharedWorkers |
| `ext/browser/storage` | `alloc, dom` | `localStorage`, `sessionStorage`, IndexedDB (`idb_open`/`put`/`get`/`delete`), Origin Private File System (`opfs_write`/`read`), Cache API, `BroadcastChannel`, and Web Locks |
| `ext/browser/graphics` | `alloc, dom` | Canvas 2D (`canvas_2d`, paths, text, RGBA pixel blitting), `OffscreenCanvas`, WebGL/WebGL2, WebGPU adapter/device/canvas, Fullscreen, Picture-in-Picture, and Screen Wake Lock |
| `ext/browser/media` | `alloc, dom` | Web Audio API (`audio_ctx_new`, oscillators, gain, `audio_beep`, AudioWorklet), Speech Synthesis & Recognition, Screen Capture (`display_media_start`), MediaDevices, `MediaRecorder`, and WebCodecs |
| `ext/browser/device` | `alloc, dom` | High-level PWA/media/RTC helpers: Service Worker registration, PWA install prompt, Notifications, Clipboard, File Picker/Saver, camera/mic streams, WebSocket & 1:1 WebRTC signaling |
| `ext/browser/pwa` | `alloc` | Server-side PWA generators: Web App Manifest (`pwa_manifest_response`), offline precaching Service Worker (`pwa_service_worker_response`), `<head>` meta tags, and device bridge tag |
| `ext/browser/sec` | `alloc, dom` | WebCrypto (`crypto_random_bytes`, `subtle_digest`, HMAC, AES-GCM), WebAuthn passkeys (`webauthn_create`/`get`), Geolocation, Permissions, WebBluetooth, WebUSB, WebSerial, WebHID, WebMIDI, and WebNFC |
| `ext/browser/ux` | `alloc, dom` | Keyboard/Pointer/Touch/Drag-Drop events, Resize/Intersection/Mutation Observers, `matchMedia`, zero-boilerplate `mount_theme_toggle`, focus/scroll/rects, timers/rAF, Web Share, Badging, Vibration, Page Visibility, Online status, Gamepad, and DeviceMotion/Orientation |

---

## 1. Authoring & Embedding a Client Module (`client/*.trn.v.md`)

Place browser modules in `client/<name>.trn.v.md` with `Only: alloc, dom`, export an `init() -> int` entrypoint, and embed them in any Pave view with `@wasm('<name>')` — the compiler builds, verifies, BLAKE3-fingerprints, and wires the `.wasm` bundle automatically:

```markdown
# my_app/client/live_canvas

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/browser` (allow: `alloc, dom`)

## Behavior
### `init() -> int`
- Returns `result == 0`
```

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(module my_app/client/live_canvas
  (use ext/browser/dom as dom)
  (use ext/browser/graphics as gfx)
  (use ext/browser/storage as st)

  (fn on_clear
    (params (ref ev_val bytes))
    (eff alloc dom)
    (ret unit)
    (body
      (let ctx (call gfx::canvas_2d "#board"))
      (do (call gfx::ctx_clear_rect ctx 0 0 640 360))
      (do (call st::local_set "strokes" "0"))
      (do (call dom::set_text "#status" "Cleared"))
      (ret unit)))

  (fn init
    (params)
    (eff alloc dom)
    (ens (eq result 0))
    (ret i64)
    (body
      (let ctx (call gfx::canvas_2d "#board"))
      (do (call gfx::ctx_fill_style ctx "#0f172a"))
      (do (call gfx::ctx_fill_rect ctx 0 0 640 360))
      (do (call dom::on "#clear-btn" "click" (closure dom::EventHandler on_clear)))
      (ret 0)))
)
```

</details>

In your HTML template (`views/index.html`), mount it with one directive:

```html
<canvas id="board" width="640" height="360"></canvas>
<button id="clear-btn">Clear</button>
<p id="status"></p>
@wasm('live_canvas')
```

---

## 2. Low-Level JS Interop & Handle Lifecycle (`ext/browser/js`)

All Web Platform modules (`net`, `storage`, `graphics`, `media`, `sec`, `ux`) sit on top of `ext/browser/js`'s integer handle table. Whenever you allocate a raw JS handle directly (`obj`, `arr`, `get`, `call*`, `new*`), release it with `js::drop(h)` (or use the `*_drop` helpers like `to_str_drop`, `then_ok_drop`) so the browser handle table stays bounded:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/browser/js as js)

(let el (call js::query_el "#chart"))
(if (not (call js::is_null el))
  (then
    (let w (call js::get_i64 el "clientWidth"))
    (do (call js::drop el))
    ...))
```

</details>

For clean integration with third-party JS libraries (like Three.js or Chart.js) without granting arbitrary `eval`, pass an explicit allowlisted callback map via `opts.js` in `TerraneWasm.load` and invoke it through `dom::js_call` / `dom::js_call_i64` / `dom::js_call_cb`.

---

## 3. Installable PWAs & Real-Time Browser Apps (`ext/browser/pwa`, `device`, `net`)

Serve a manifest and offline Service Worker directly from your Terrane server with `ext/browser/pwa`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/browser/pwa as pwa)

; Server routes:
; GET /manifest.webmanifest -> pwa::pwa_manifest_response("PeerCall", "PeerCall", "/", "#0f172a", "#0f172a", "/icon.svg")
; GET /sw.js                -> pwa::pwa_service_worker_response("peercall-v1", "/,/manifest.webmanifest,/icon.svg")
```

</details>

See two complete flagship examples in the repository:
- **[`examples/skypulse/`](https://github.com/bradwestness/terrane/tree/main/examples/skypulse)** — Isomorphic browser Wasm (`client/radar.trn.v.md`) + bidirectional Three.js 3D word cloud (`client/cloud.trn.v.md`) over live SSE.
- **[`examples/peercall/`](https://github.com/bradwestness/terrane/tree/main/examples/peercall)** — Installable PWA + 1:1 WebRTC video/audio call built with `ext/browser/{pwa,device}`.

---

**Prev:** [[Messaging & Event Streaming|Ext-Messaging-and-Streaming]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]]
