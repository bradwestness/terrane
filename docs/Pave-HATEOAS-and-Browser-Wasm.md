# Pave: HATEOAS, Client Interactions & Browser Wasm

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

Instead of shipping React, Vue, HTMX, or an npm bundle, Pave embeds **`ext/pave/client`**—a ~27 KB Z3-verified Terrane WebAssembly module (`Only: alloc, dom`) powered by `ext/browser/dom`—directly into your HTML layout. Your server returns HTML fragments; Pave's verified Wasm driver handles clicks, forms, uploads, DOM morphing, View Transitions, CSRF headers, history navigation, and SSE live updates in the browser.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Booting the Zero-CDN Pave Client

Embed the Pave Wasm client in your layout using `ext/pave/hyper`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/pave/hyper as hyper)
(use ext/pave/guard as guard)

; Standard layout (no inline CSP nonce):
(let client_tag (call hyper::pave_client_script_tag))

; Strict nonce-based Content-Security-Policy (recommended for production):
(let nonce (call guard::csp_nonce))
(let csp   (call guard::csp_header_with_nonce nonce ""))
(let client_tag (call hyper::pave_client_script_tag_nonce nonce))
```

</details>

Pass `client_tag` as a `raw` parameter (`@raw(pave_client)`) inside `<head>` or before `</body>`.

---

## 2. Declarative `pave-*` Attribute Reference

| Attribute | Example | Behavior |
| :--- | :--- | :--- |
| `pave-get`, `pave-post`, `pave-put`, `pave-patch`, `pave-delete` | `pave-post="/notes"` | Issues an async `fetch` with the matching HTTP verb. Automatically injects `X-CSRF-Token` from `<meta name="csrf-token">` on mutating requests. |
| `pave-target` | `pave-target="#notes-list"` | CSS selector identifying where to swap the server's HTML response (defaults to the triggering element). |
| `pave-swap` | `pave-swap="morph:innerHTML"` | Swap strategy: `innerHTML` (default), `outerHTML`, `beforeend`, `afterbegin`, `beforebegin`, `afterend`, `delete`, `none`, `body` (replaces `<title>` & `<body>`), `morph` / `morph:innerHTML` / `morph:outerHTML` (keyed, focus-preserving DOM diffing). Append ` transition:true` for View Transitions. |
| `pave-swap-oob` | `<span id="count" pave-swap-oob="true">5</span>` | Out-of-band swap updating secondary elements anywhere in the document alongside the primary swap. Supports `true` (outerHTML by `id`) or targeted `mode:#selector` (e.g. `innerHTML:#banner`). |
| `pave-trigger` | `pave-trigger="input delay:200ms"` | Custom event trigger (`click`, `submit`, `input`, `change`, `keyup`, etc.) with optional `delay:Nms` debouncing. |
| `pave-vals` | `pave-vals='{"filter":"open"}'` | Merges static JSON key/value pairs into the request parameters. |
| `pave-confirm` | `pave-confirm="Delete this note?"` | Prompts `window.confirm(...)` before dispatching the request. |
| `pave-boost` | `<body pave-boost="true">` | Progressively enhances regular same-origin `<a href>` links and `<form>` elements into Pave AJAX navigations with `history.pushState` (respecting Cmd/Ctrl/Shift/Alt clicks, `target`, and `download`). |
| `pave-push-url` | `pave-push-url="true"` or `"/notes/42"` | Pushes the request URL (or explicit URL) into browser history; Back/Forward triggers `popstate` restoration with `Pave-History-Restore-Request: true`. |
| `pave-reset` | `pave-reset="true"` | Resets `<form>` inputs automatically after a successful `2xx` swap (kept intact on `422` validation errors so the user does not lose typed input). |
| `pave-indicator` | `pave-indicator="#spinner"` | Adds CSS class `pave-request` to matching elements while the request is in flight. |
| `pave-disabled-elt` | `pave-disabled-elt="this"` | Disables matching controls (plus auto-disables submit buttons during flight) to prevent double submissions. |
| `pave-encoding` | `pave-encoding="multipart/form-data"` | Encodes `<form>` payloads as native `FormData` (supporting `<input type="file">` binary uploads). |
| `pave-transition` | `pave-transition="true"` | Wraps the DOM swap in `document.startViewTransition(...)` when supported by the browser. |
| `pave-sse` / `pave-sse-swap` / `pave-sse-close` | `pave-sse="/events"` | Opens a live `EventSource` and swaps incoming named SSE events straight into the DOM. |

---

## 3. Keyed DOM Morphing & `422` Validation Swaps

### Focus-Preserving DOM Morphing
Use `pave-swap="morph:innerHTML"` (or `morph:outerHTML`) when updating lists, search results, or forms while preserving cursor selection, focus, `<details>` open state, and CSS transitions. Elements with matching `id` attributes are reconciled in place by `ext/browser/dom`'s pure-Terrane morpher (`10_morph.trn`).

### Inline `422 Unprocessable Entity` Swaps
`ext/pave/client` swaps `2xx`, `3xx`, and **`422`** responses (verified via Z3-proved `should_swap_status`). On a `422` response:
- The form is **not** reset (`pave-reset` is skipped).
- Combine with `Pave-Retarget: #form-errors` and `Pave-Reswap: innerHTML` via `papp::res_pave_headers` to inject field errors cleanly above the form without wiping user input.

---

## 4. Server-Driven `Pave-*` Request & Response Headers

### Incoming Request Headers (Sent Automatically by `ext/pave/client`)

| Header | `ext/pave/app` Helper | Meaning |
| :--- | :--- | :--- |
| `Pave-Request: true` | `papp::req_is_pave(req)` | Request originated from Pave Wasm client |
| `Pave-Boosted: true` | `papp::req_is_pave_boosted(req)` | Request came from a `pave-boost="true"` link/form |
| `Pave-History-Restore-Request: true` | `papp::req_is_history_restore(req)` | Browser Back/Forward cache-miss restore |
| `Pave-Target` | `papp::req_pave_target(req)` | Target element `id` |
| `Pave-Trigger` | `papp::req_pave_trigger(req)` | Triggering element `id` |
| `Pave-Current-Url` | `hyper::pave_current_url(hdrs)` | Current browser `location.href` |

### Outgoing Response Headers (Server Controls Browser Behavior)

Use `papp::res_pave_headers(res, status, html, retarget, reswap, trigger, push_url)` on `ext/http/app` (or `hyper::pave_with_*` on `std/http/server` envelopes):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; On 422 validation error: retarget to #form-errors, emit CustomEvent("formInvalid")
(do (call papp::res_pave_headers res 422 err_html "#form-errors" "innerHTML" "formInvalid" ""))

; On 200 success: swap main target, emit CustomEvent("noteSaved"), push /notes/42
(do (call papp::res_pave_headers res 200 list_html "" "" "noteSaved" "/notes/42"))
```

</details>

| Header | Client Behavior |
| :--- | :--- |
| `Pave-Redirect: /path` | Navigates `window.location` (client verifies safe URL via Z3-proved `is_safe_url`, rejecting `javascript:`/`data:`/`//`) |
| `Pave-Refresh: true` | Triggers `window.location.reload()` |
| `Pave-Retarget: #sel` | Overrides `pave-target` for this response |
| `Pave-Reswap: mode` | Overrides `pave-swap` for this response |
| `Pave-Push-Url: /path` | Pushes a validated safe URL into `window.history` |
| `Pave-Trigger: myEvent` or `{"myEvent":{"id":42}}` | Dispatches a DOM `CustomEvent` (with optional JSON `detail`) on the target element |

---

## 5. Custom Browser Wasm (`client/*.trn.v.md`) & Web Platform APIs

When a page needs interactive client logic beyond HATEOAS (offline-first state, Canvas/WebGL/WebGPU, WebAudio, WebRTC, or Three.js interop), add a browser module under `<plate>/client/` with `Only: alloc, dom` and embed it with `@wasm('app')`:

```tarmac
<!-- views/dashboard.trn.html -->
<div id="radar"></div>
@wasm('radar')
```

Browser modules can import pure sibling modules from your Plate (isomorphic code sharing between server and browser!) plus any of Terrane's pay-for-what-you-import Web Platform APIs:
- `ext/browser/{js,dom}` — Typed JS handle FFI, DOM manipulation, morphing, events, fetch, SSE
- `ext/browser/{pwa,device}` — Manifest, ServiceWorker, Notifications, Clipboard, Files, Camera/Mic, WebSockets, WebRTC
- `ext/browser/storage` — `localStorage`, IndexedDB, OPFS, Cache API, `BroadcastChannel`, Web Locks
- `ext/browser/graphics` — Canvas 2D, `OffscreenCanvas`, WebGL/WebGL2, WebGPU, Fullscreen, PiP
- `ext/browser/media` — WebAudio, Web Speech, Screen Sharing, `MediaRecorder`, WebCodecs
- `ext/browser/net` — Streaming `fetch`, `AbortController`, WebSockets, WebRTC DataChannels, WebTransport, Web Workers
- `ext/browser/ux` — Pointer/Touch/DnD, `ResizeObserver`/`IntersectionObserver`/`MutationObserver`, History, Gamepad
- `ext/browser/sec` — WebCrypto, WebAuthn/Passkeys, Geolocation, WebBluetooth/USB/Serial/HID/MIDI/NFC

See [`examples/skypulse/`](https://github.com/bradwestness/terrane/tree/main/examples/skypulse) and [`examples/peercall/`](https://github.com/bradwestness/terrane/tree/main/examples/peercall) for live examples.

---

**Previous:** [[Static Assets & Streaming|Pave-Assets-and-Static-Files]] · **Next:** [[Forms, Data Binding & Flash|Pave-Forms-Data-Binding-and-Flash]]
