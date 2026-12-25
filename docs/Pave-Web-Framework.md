# Pave — The Paved Path for Terrane Web Apps

**Pave** (`plates/ext/pave/`) is Terrane's opinionated, compile-time verified **HATEOAS** web framework—100% Terrane on both server and browser with zero third-party JS. It combines human-readable templates (`views/`), BLAKE3-fingerprinted static assets (`## Assets`), server-rendered HTML partials driven by Pave's own **3.6 KB Z3-verified Terrane WebAssembly HATEOAS client** (`ext/pave/client` + `ext/browser/bridge`), bidirectional JS ↔ Terrane closure interop when you want browser APIs or 3D libraries like Three.js, and single-binary native AOT deployment—without Node.js, npm, CDN JS libraries, or bundlers.

> **Why Pave?** In Terrane, human-authored specs (`.trn.v.md`) and top-level layout files (`views/*.html`, `assets/*.css`, `assets/icons/*.svg`) stay clean and reviewable in pull requests, while the compiler mechanically verifies XSS safety, safe URL schemes, balanced markup, asset existence, capability confinement, and Z3 contracts before a single byte of machine code is emitted.

---

## 1. Architecture & One-Way Layering

Pave sits cleanly at the top of Terrane's strictly unidirectional library stack:

```text
  Your App Plate (views/*.{html,xml,svg} + assets/ + controllers)
       │
       ├──► ext/pave       (HATEOAS web layer: page, hyper, client.wasm, attrs, dev, static)
       │        │
       ├──► ext/browser    (browser WebAssembly bridge + `dom` capability + JS closure interop)
       │        │
       ├──► ext/http       (pure HTTP transport: compression, CORS, Bearer auth, client/server)
       │        │
       └──► std            (low-level primitives: std/http, std/html, std/json, std/db, std/compress)
```

- **`plates/std/`** stays minimal and unopinionated (`std/http`, `std/html/builder`, `std/json`, `std/db/file_store`).
- **`plates/ext/http/`** owns pure HTTP protocol middleware and transport ergonomics (`zstd > gzip > deflate` negotiation, security headers, CORS, Bearer auth, retries, circuit breaker, access logs) with zero HTML or browser knowledge.
- **`plates/ext/pave/`** owns the web application layer: page vs partial responses, Pave HATEOAS headers and attributes (`pave-*`), the embedded 3.6 KB verified Terrane WebAssembly HATEOAS browser driver (`ext/pave/client`), safe redirects, query/form extraction, runtime disk streaming, and `terrane dev` browser live-reload.

---

## 2. Standard Pave Project Layout

```text
my_app/
├── _plate.trn.v.md          # Permissions ceiling, ## Assets, ## Dependencies, ## Limits
├── domain.trn.v.md          # Z3-verified domain logic & storage
├── web.trn.v.md             # Pave HTTP router & controller specs
├── main.trn.v.md            # CLI + HTTP/1.1 server entrypoint
├── assets/                  # Top-level static files (compiled into <plate>/assets)
│   ├── app.css
│   └── icons/
│       └── check.svg
├── client/                  # Optional browser-targeted Terrane Wasm modules (Only: alloc, dom)
│   └── app.trn.v.md         # Auto-compiled & fingerprinted; mounted via @wasm('app')
├── views/                   # Top-level compile-time verified templates (<plate>/views/<stem>)
│   ├── page.html
│   ├── item_row.html
│   └── feed.xml
└── .trn/                    # Agent-authored canonical Terrane IR implementations
```

All files under `views/`, `assets/`, and `client/` are compiled automatically during `terrane verify` / `terrane build` / `terrane dev`—zero generated code or `.wasm` artifacts need to be checked into git.

---

## 3. Compile-Time Verified Templates (`views/`)

Every file in `views/` synthesizes a zero-dependency, Z3-verified virtual module `<plate>/views/<stem>` exporting `render(...) -> bytes`. Template escaping and structural rules are selected automatically by file extension:

| Extension | Escaping & Compile-Time Verification Rules |
| :--- | :--- |
| `.html` | HTML5 auto-escaping (`&`, `<`, `>`, `"`, `'`), balanced start/end tags (aware of HTML5 void tags), safe URL filtering on `href`/`src`/`action`/`formaction`/`pave-*` (neutralizing `javascript:`/`data:` -> `#`), `@asset('...')`, `@svg('...')` |
| `.xml`, `.rss`, `.atom` | Strict case-sensitive XML (no HTML void-tag shortcuts), XML `&apos;` escaping, `<?xml ...?>` declarations, `<![CDATA[...]]>` sections |
| `.svg` | Strict XML disallowing `<script>` tags and filtering unsafe `href`/`xlink:href` URLs |
| `.json` | RFC 8259 JSON string escaping for `{{ var }}` interpolations |
| `.txt`, `.md` | Plain UTF-8 interpolation without markup escaping |

### Template Directives

```html
<!-- @params title: bytes, done: bool, tog_url: bytes, rows: raw -->
<div class="todo-row">
  @if (done)
  <button pave-post="{{ tog_url }}" pave-target="#todo-list">@svg('icons/check.svg')</button>
  <span class="todo-done">{{ title }}</span>
  @else
  <button pave-post="{{ tog_url }}" pave-target="#todo-list">@svg('icons/circle.svg')</button>
  <span>{{ title }}</span>
  @endif
  @raw(rows)
</div>
```

- **`<!-- @params name: type, ... -->`** — Declares the exact typed signature of `render(...)` and `render_into(...)`. Supported types: `bytes` (auto-escaped), `raw` (pre-verified trusted fragment), `bool`, and `int`.
- **`@extends('layout.html')` / `@slot('name')...@endslot` / `@yield('name'[, 'fallback'])`** — Compile-time layout inheritance (up to 4 levels deep) expanding slots into layouts before HTML tag-balance verification.
- **`@include('partial.html')`** — Compile-time partial inclusion from `views/` (up to 8 passes, with strict path-traversal rejection).
- **`@each (item in items) ... @endeach`** — Compile-time verified newline-delimited list iteration (up to 4 nested loops) with automatic XSS escaping on `{{ item }}` and balanced HTML tag checks.
- **`{{ expr }}`** — Context-aware auto-escaped interpolation. Inside URL attributes (`href`, `src`, `action`, `pave-get`, `pave-post`, etc.), unsafe schemes are neutralized automatically.
- **`@raw(var)`** — Splices a `raw` parameter directly (for composing child view outputs).
- **`@if (cond)` / `@if (!cond)` / `@else` / `@endif`** — Conditional blocks verified for balanced tags across every branch.
- **`@asset('app.css')`** — Compile-time folds to the BLAKE3-fingerprinted URL (e.g., `/static/app.a1b2c3d4.css`); fails compilation if the file does not exist in `assets/`.
- **`@svg('icons/check.svg')`** — Compile-time inlines a validated SVG from `assets/` (rejecting `<script>` tags at compile time).
- **`@wasm('app')`** (or **`@wasm('app', bridge='MyBridge.createBridge', opts='{"k":1}')`**) — Auto-compiles `client/app.trn.v.md` (`Only: alloc, dom`) into `.trn/build/client/app.wasm` alongside the shared `terrane.boot.mjs` ES module loader, bundles both into `<plate>/assets` with BLAKE3-fingerprinted immutable URLs, validates the module existence and dotted JS bridge identifier at compile time, and emits a single strict-CSP `<script type="module" src="/static/terrane.boot.<h8>.mjs" data-wasm="/static/app.<h8>.wasm"...></script>` tag powered by `WebAssembly.instantiateStreaming` with zero inline `<script>` ceremony. Browser modules under `client/` can also directly import pure sibling modules from the same Plate (e.g., `my_app/radar`).

---

## 4. Static Assets (`## Assets`: `(embed)`, `(disk)`, and `(external)`)

Declare static asset mounts in `_plate.trn.v.md`:

```markdown
## Assets
- `/static/` <- `assets/` (embed)
- `/media/` <- `public/media/` (disk)
- `/cdn/` <- `https://cdn.example.com/v1/` (external)
```

- **`(embed)` (default):** Embeds small CSS/JS/SVG assets directly into `<plate>/assets` with BLAKE3-fingerprinted URLs (`assets::url("app.css")` -> `"/static/app.<8-hex>.css"`), zero runtime disk I/O, `assets::inline`, `assets::etag`, `assets::mime`, and `assets::serve(target, req_headers)` (`200`/`304`, immutable `Cache-Control`).
- **`(disk)`:** Keeps large or mutable files (images, podcasts, video, blog archives) **out of the compiled executable** while validating the relative directory at compile time. Pair `assets::mount_root("/media/")` with **`ext/pave/static::static_serve_file`** to stream files directly from disk in 64 KB chunks with Z3-proved path-traversal/dotfile rejection, O(1) BLAKE3 `ETag`/`304`, and `206 Partial Content` byte-range streaming.
- **`(external)`:** Resolves `assets::url("/cdn/hero.webp")` straight to `"https://cdn.example.com/v1/hero.webp"` (validating `https://`/`http://` at compile time, never touching local disk).

---

## 5. `plates/ext/pave/` Modules

### `ext/pave/page` — MVC Responses, Full-vs-Partial Negotiation & Input Helpers

- `route_path(target)` — Strips `?query` from an HTTP request target.
- `query_or(target, key, fallback)` / `form_or(body, key, fallback)` — URL-decoded query and `application/x-www-form-urlencoded` field extraction with defaults.
- `html_ok(body)` / `partial_ok(body)` — `200 OK` `text/html; charset=utf-8` responses (`partial_ok` attaches `Vary: Pave-Request`).
- `xml_ok(body)` / `rss_ok(body)` — `200 OK` `application/xml` and `application/rss+xml` responses for feeds and sitemaps.
- `page_or_partial(req_headers, full_html, partial_html)` — Returns `partial_ok(partial_html)` for non-boosted Pave HATEOAS requests and `html_ok(full_html)` (with `Vary: Pave-Request`) for full browser navigations.
- `redirect_see_other(url)` / `redirect_smart(req_headers, url)` — Safe `303 See Other` (or `Pave-Redirect` for Pave requests) that neutralizes unsafe schemes like `javascript:` to `/`.

### `ext/pave/router` & `ext/pave/app` — Zero-Alloc Routing, RFC 9457 Errors & `ext/http/app` Bridge

- **`ext/pave/router`** (`Only: alloc`): Zero-allocation typed multi-parameter URL matching (`:param`, `:id:int`, `*wildcard`), route group joining (`route_group_path`), RFC 3986 reverse URL formatting (`url_for_*`), `Accept` negotiation (`accepts_json`, `negotiate_format`), RFC 9457 `application/problem+json` (`problem_json`, `problem_or_html`), and `405 Allow` (`method_not_allowed`).
- **`ext/pave/app`** (`Only: alloc, net`): Bridges Pave views (`res_html_sb`, `res_partial_sb`, `res_page_or_partial`), typed routing (`req_route_match`, `req_param_i64`, `req_param_str`), `422` validation swaps (`res_html_422`, `res_pave_headers`), smart redirects, RFC 9457 errors, and `/__dev/boot` + `/favicon.ico` directly onto `ext/http/app`.

### `ext/pave/{forms,flash,guard}` — Core Web-App Batteries

- **`ext/pave/forms`** (`Only: alloc`): Structured `FormErrors` validation (`validate_required`, `validate_len`, `validate_email`, `validate_int_range`) with XSS-escaped HTML (`errors_render_html`) and RFC 9457 `422` JSON field errors (`errors_render_problem_json`), plus a zero-copy streaming RFC 7578 `multipart/form-data` parser (`form_multipart_boundary`, `multipart_next`, `multipart_field`, `multipart_file`).
- **`ext/pave/flash`** (`Only: alloc, rng`): One-shot AEAD-encrypted flash cookies (`__pave_flash`, ChaCha20-Poly1305) with automatic consume-on-read and XSS-safe banner rendering (`flash_set_cookie`, `flash_read`, `flash_attach`, `flash_consume_resp`, `flash_render_html`).
- **`ext/pave/guard`** (`Only: alloc, rng, net`): Session & CSRF helpers (`req_session`, `csrf_mint_for_session`, `csrf_meta_tag`, `csrf_hidden_input` — auto-injected as `X-CSRF-Token` by `ext/pave/client`), strict CSP nonces (`csp_nonce`, `csp_header_with_nonce`), fail-closed route guards (`require_session`, `require_csrf`, `require_cel_policy`), and CSPRNG-salted PBKDF2-SHA256 / Argon2id password KDF helpers.

### `ext/pave/{pubsub,ops,testing}` — Real-Time PubSub, Ops Mounts & Zero-Socket Controller Testing

- **`ext/pave/pubsub`** (`Only: alloc, clock, fs, net, rng`): Bounded in-process topic PubSub hub (`PubSubHub`) fanning out Server-Sent Events (`pubsub_publish_sse`, `pubsub_heartbeat_sse`) and RFC 6455 WebSocket text frames (`pubsub_publish_ws_text`) with automatic dead-socket reaping, plus 1-line `res_upgrade_ws_app` (and `ext/http/app::res_upgrade_sse` / `res_hijack`) detaching live sockets from `ext/http/app`'s event loop.
- **`ext/pave/ops`** (`Only: alloc, net`): Built-in `GET /healthz`, `GET /readyz` (`200`/`503`), and Prometheus `GET /metrics` mounts (`OpsMetrics`, `handle_ops_routes`).
- **`ext/pave/testing`** (`Only: alloc, clock, fs, io, net, rng`): Zero-socket in-process controller test harness (`test_request`, `test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`, `test_resp_header`, `test_resp_contains`) exercising `ext/http/app::AppHandler` directly in memory.

### `ext/pave/hyper` & `ext/pave/client` — Zero-CDN Terrane WebAssembly HATEOAS

- Request inspection: `is_pave_request(headers)`, `is_pave_boosted(headers)`, `is_pave_history_restore(headers)`, `pave_target_header(headers)`, `pave_trigger_id(headers)`, `pave_current_url(headers)`.
- Response headers: `pave_redirect(url)`, `pave_with_trigger(resp, event)`, `pave_with_reswap(resp, strategy)`, `pave_with_retarget(resp, selector)`, `pave_with_push_url(resp, url)`, `pave_with_refresh(resp)`.
- Browser runtime: `pave_client_script_tag()` (or `pave_client_script_tag_nonce(nonce)` for strict nonce-based CSP) embeds `ext/browser/bridge` (`window.TerraneWasm`) plus the compiled Z3-verified `ext/pave/client` WebAssembly HATEOAS engine (`Only: alloc, dom`) directly into your layout—handling declarative `pave-*` clicks/forms, `pave-boost`, `pave-indicator`, `pave-disabled-elt`, `pave-encoding` (`FormData` uploads), `pave-transition` (`startViewTransition`), keyed/focus-preserving DOM `morph`, targeted OOB swaps, `422` validation swaps, auto-injected `X-CSRF-Token`, `popstate` history restore, and `Pave-*` response headers with zero third-party JS.

### `ext/pave/attrs` — Programmatic `HtmlBuilder` HATEOAS & SSE Attributes

When building HTML fragments programmatically via `std/html/builder::HtmlBuilder`, `ext/pave/attrs` provides Z3-verified `pave_get`, `pave_post`, `pave_put`, `pave_patch`, `pave_delete`, `pave_target`, `pave_swap`, `pave_swap_oob`, `pave_trigger`, `pave_vals`, `pave_confirm`, `pave_boost`, `pave_push_url`, `pave_reset`, plus SSE helpers (URL-sanitized `pave_sse`, `pave_sse_swap`, `pave_sse_close`). Z3 statically enforces `h.in_open_tag == 1` across Plates so attributes can never be emitted after closing a start tag.

### `ext/pave/static` — Runtime Disk Static Asset Streaming

For `(disk)` mounts and large/mutable media, `ext/pave/static` streams files directly from disk in bounded 64 KB `pread` chunks (`static_serve_file`) with Z3-proved path-traversal & dotfile rejection (`static_resolve_safe_path`), O(1) BLAKE3 `ETag`/`304 Not Modified`, and RFC 9110 `206 Partial Content` / `416` byte-range streaming.

### `ext/browser/{pwa,device,storage,graphics,media,net,ux,sec}` — Opt-In Web Platform API Suite

When a Pave app wants installable Progressive Web App support or rich browser Web Platform APIs—with zero extra JS and pay-for-what-you-import Wasm tree-shaking—import only the modules you need inside your `client/<name>.trn.v.md` (`Only: alloc, dom`) module:

- **Server (`ext/browser/pwa`):** `pwa_manifest_response(...)` (`/manifest.webmanifest`), `pwa_service_worker_response(...)` (`/sw.js`), `pwa_head_tags(...)`, and `device_bridge_script_tag()`.
- **Core DOM & Device (`ext/browser/{js,dom,device}`):** Typed JS handle FFI (`js`), DOM/Pave/SSE/fetch (`dom`), and PWA install, ServiceWorker, Notifications, Clipboard, Files API (raw `bytes` + base64), Camera/Mic, WebSockets, and 1:1 WebRTC (`device`). See [`examples/peercall/`](../examples/peercall/README.md).
- **Storage & Cross-Tab (`ext/browser/storage`):** `localStorage`/`sessionStorage`, IndexedDB, OPFS (raw `bytes`), window `Cache` API, `BroadcastChannel`, and Web Locks.
- **Graphics & Display (`ext/browser/graphics`):** Canvas 2D (including raw RGBA `ImageData`), `OffscreenCanvas`, WebGL/WebGL2, WebGPU, Fullscreen, Picture-in-Picture, and Screen Wake Lock.
- **Media, Audio & Speech (`ext/browser/media`):** WebAudio (`AudioContext` + `AudioWorklet`), Web Speech (TTS/STT), `getDisplayMedia` screen sharing, `enumerateDevices` camera/mic switching, `MediaRecorder` (raw `bytes` chunks), and WebCodecs.
- **Networking & Workers (`ext/browser/net`):** Streaming `fetch` + `AbortController` + `sendBeacon`, multi-peer text & binary WebSockets, WebRTC DataChannels, WebTransport, Web Push (`PushManager`) & Background Sync, and Web Workers / `SharedWorker`.
- **Input, Observers & Mobile UX (`ext/browser/ux`):** Keyboard/Pointer/Touch/Drag-and-Drop events, `ResizeObserver`/`IntersectionObserver`/`MutationObserver`, `matchMedia`, focus/layout, cancellable timers, Web Share, App Badging, Vibration, Page Visibility, `popstate`/History, online/offline, Gamepad, and DeviceMotion/Orientation.
- **Security, Identity & Hardware (`ext/browser/sec`):** WebCrypto (`crypto.getRandomValues` + `crypto.subtle` SHA/HMAC/AES-GCM), WebAuthn/Passkeys, Geolocation, Permissions API, WebBluetooth, WebUSB, WebSerial, WebHID, WebMIDI, and WebNFC.

### `ext/pave/dev` — `terrane dev` Browser Live-Reload

- `is_dev_boot_request(method, path, boot_id)` — Matches `GET /__dev/boot` when `--dev` mode is active.
- `dev_boot_response(boot_id)` — Serves `boot_id` with `Cache-Control: no-store`.
- `dev_reload_script()` — Compact inline script polling `/__dev/boot` every 500 ms so browsers automatically reload whenever `terrane dev` swaps in a rebuilt binary.

---

## 6. Fast Dev Loop & Single-Binary Production Deploy

```bash
# Watch .trn, .trn.v.md, views/, and assets/ with automatic rebuild + browser reload
terrane dev examples/weather -- serve --dev --port 8080

# Verify all Z3 contracts, view templates, and assets
terrane verify examples/notes

# Compile to a standalone zero-dependency native executable (templates + CSS + SVGs + SQLite baked in)
terrane build examples/notes --native -o notes
./notes --port 8080 --db-dir ./notes_data
```

Compose `ext/pave` with `ext/http/middleware` (`MW_DEFAULT_SERVER`) in your HTTP handler to automatically add negotiated `zstd > gzip > deflate` response compression (`Vary: Accept-Encoding`) and standard security headers (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`) across both rendered pages and static assets.

---

## 7. File-Backed Persistence: Pave + `ext/sqlite`

For relational persistence without standing up an external database server, pair **Pave** with **`plates/ext/sqlite/`** (`ext/sqlite/db`) — embedded **SQLite 3.55.0** compiled ahead-of-time via `## Wasm` streaming native codegen straight into your single-file executable (zero `libsqlite3.so` / `sqlite3.dll` dependencies):

```lisp
(use ext/sqlite/db as sq)

(let db (call sq::open_file "./data" "notes.db"))
(let _s (call sq::exec db "CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY, title TEXT, body TEXT);"))
(let _i (call sq::exec_two_text db "INSERT INTO notes(title, body) VALUES(?1, ?2)" title body))
(let json (call sq::query_all_json db "SELECT id, title, body FROM notes ORDER BY id DESC"))
```

- File-backed databases run through a capability-sandboxed WASI Preview 1 VFS pinned strictly to the directory passed to `open_file(dir, filename)` (`open_file_readonly` enforces `fs_ro = true`).
- Parameterized statements (`prepare`, `bind_int`, `bind_text`, `bind_null`, `step`, `col_int`, `col_text`, `query_json`) prevent SQL injection by construction.

---

## 8. Reference Examples

- **[`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes)** — Flagship dual-mode **Pave + SQLite + CLI + JSON API** app pairing `views/*.html`, `## Assets` CSS & Lucide SVGs, `ext/pave/{page,dev}`, declarative `## Config`/`## Services`/`## Routes`, and embedded file-backed **SQLite 3.55.0** (`ext/sqlite/db`) in a single self-contained native binary.
- **[`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather)** — Full Open-Meteo 7-day weather dashboard using Pave (`views/*.html`, strict XML RSS 2.0 `views/feed.xml`, `assets/` CSS + 16 weather icons, `ext/pave/{page,hx,dev}`), `ext/http/{client,middleware,server}`, `ext/storage/cache`, and `ext/cli/app`.
- **[`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot)** — Polyglot full-text documentation search engine pairing a BLAKE3-pinned Rust `## Wasm` library (`fst` v0.4.7 + `rust-stemmers` v1.2.0 + Okapi BM25, `Only: alloc`) with a live Pave WebAssembly HATEOAS search-as-you-type web UI.
- **[`examples/skypulse/`](https://github.com/bradwestness/terrane/tree/main/examples/skypulse)** — Live Bluesky Jetstream `wss://` + SSE radar console running auto-bundled `client/app.trn.v.md` (`Only: alloc, dom`, mounted via `@wasm('app', bridge='SkyPulseWordCloud.createBridge')`, sharing pure `skypulse/radar`) with bidirectional JS ↔ Terrane closure interop driving an interactive Three.js 3D trending word cloud.
- **[`examples/peercall/`](https://github.com/bradwestness/terrane/tree/main/examples/peercall)** — Installable 1:1 WebRTC video call, chat, and file-drop PWA using `ext/browser/{pwa,device}`, RFC 6455 WebSocket room signaling, and auto-bundled `client/app.trn.v.md` mounted via `@wasm('app', bridge='TerraneDevice.createBridge', opts='...')`.
