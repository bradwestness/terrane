# Pave — The Application Framework Family for Terrane

**Pave** is Terrane's three-pronged, formally verified application framework family—sharing one Z3-proved `Only: alloc` domain core and compile-time verified HTML/SVG views across **Web**, **Desktop**, and **Mobile** with zero Node.js, zero npm, and zero Electron (see also the [Pave Family Monograph](https://terrane.westness.cc/pave.html) and the [Pave Demo Video](https://youtu.be/yeB1y1o6AcQ)).

| Prong | Platforms | Stack & Capabilities | Guide |
| :--- | :--- | :--- | :--- |
| **Pave (Web)** | Browser + Linux / macOS / Windows servers | 19 `ext/pave/*` modules (100% `ffi`-free), compile-time `views/*.{html,xml,svg}`, `~27 KB` Wasm HATEOAS client, Light-DOM `<pave-*>` Web Components, tectonic Pave SVG favicon, OIDC, SSE/WS + vendor-neutral `pubsub_backplane`, SQLite/Postgres/MySQL/MSSQL, OTel | This page + 8 topic guides below |
| **Pave Desktop** | Linux · macOS · Windows desktop | `ffi/pave_desktop/app`, OS WebViews, bounded event ring, zero-dep D-Bus SNI tray, live OS theme sync, `## App` manifest, embedded PE `.rsrc` & `.icns`, persistent `PAVE_DATA_DIR`, `terrane init --desktop`, `terrane bundle`/`install` | [[Pave Desktop & Mobile\|Pave-Desktop]] |
| **Pave Mobile** | Android · iOS | Shared `Only: alloc` core + `ffi/pave_mobile/{app,device,sensors,media,storage}` TLV runtime, least-privilege `Device:` caps, `PAVE_DATA_DIR` SQLite persistence, `--target android-arm64` Gradle/Kotlin APK, `--target ios-arm64` App-Store-clean `XCFramework` + Swift `WKWebView`, and framework-agnostic `AndroidShell`/`IosShell` overlays | [[Pave Desktop & Mobile\|Pave-Desktop]] |

> **Spec-first workflow — you never have to hand-write `.trn`:** Humans author `views/*.html`, `assets/*`, and `.trn.v.md` boundaries (`## Permissions`, `## Dependencies`, `## Assets`, `## Config`, `## Routes`, `## Behavior`). Projects scaffolded with `terrane init <name> --pave` (or `--web` / `--api`) bundle `.agents/skills/pave-architect/SKILL.md` and `.mcp.json` so your AI agent interviews you about persistence, caching, auth, realtime, and OTel, calls `terrane_pave_plan` / `terrane_pave_audit` / `terrane_std_catalog` via [[MCP Compiler Oracle|MCP-Oracle]], and synthesizes `.trn/` automatically. In the topic guides below, `.trn` implementation snippets are collapsed inside **Under the hood** blocks.

---

## Topic Guides

### Pave (Web)
- **[[Routing, Controllers & Negotiation|Pave-Routing-and-Requests]]** — Multi-core `ext/http/app`, typed `:param` / `:id:int` / `*wildcard` routing, route groups, reverse URLs, `Accept` negotiation, RFC 9457 `problem+json`, `405 Allow`, and full-vs-partial rendering.
- **[[Tarmac Views, Layouts & Templates|Pave-Views-and-Templates]]** — Compile-time verified **Tarmac** `views/*.{html,xml,rss,svg,json}` (shared across Pave, [[Blacktop|Blacktop]], and Bitumen), `@extends`/`@slot`/`@yield`, `@include`, `@each`, `@if`, context-aware XSS escaping, `@asset`/`@svg`/`@wasm`, and `HtmlBuilder` + `ext/pave/attrs`.
- **[[Static Assets & Streaming|Pave-Assets-and-Static-Files]]** — Declarative `## Assets` (`embed`, `disk`, `external`), BLAKE3 fingerprinting, `ETag`/`304`, `ext/pave/static` `206` byte-range `sendfile` streaming, and `.br`/`.gz` compression.
- **[[HATEOAS & Browser Wasm|Pave-HATEOAS-and-Browser-Wasm]]** — Zero-CDN `ext/pave/client` Wasm driver, all `pave-*` attributes, keyed DOM `morph` (`pave-preserve`), Light-DOM `<pave-*>` Web Components (`ext/pave/components`), View Transitions, OOB swaps, `pave-boost`, `Pave-*` headers, custom `client/*.trn.v.md`, and `ext/browser/*` APIs.
- **[[Forms, Data Binding & Flash|Pave-Forms-Data-Binding-and-Flash]]** — Query/form/JSON/`terrane gen` data binding, `FormErrors` validation, `422` HTML & RFC 9457 swaps, streaming `multipart/form-data` uploads, and one-shot AEAD flash cookies.
- **[[Auth, Sessions, CSRF & Policies|Pave-Auth-Security-and-Policies]]** — Google/OIDC OAuth 2.0 (`ext/pave/oidc`), encrypted stateless sessions & key rotation, Argon2id/PBKDF2 passwords, auto-injected CSRF protection, strict CSP nonces, `require_session`, and declarative CEL authorization (`require_cel_policy`).
- **[[Real-Time SSE, WebSockets & PubSub|Pave-Realtime-SSE-and-WebSockets]]** — Socket hijacking (`res_hijack`, `res_upgrade_sse`, `res_upgrade_ws_app`), in-process `PubSubHub` topic fan-out, dead-socket reaping, `pave-sse`, and multi-worker scaling.
- **[[Persistence, Observability & Testing|Pave-Data-Persistence-Observability-and-Testing]]** — Persistent `ext/pave/storage` (`PAVE_DATA_DIR`), SQLite on-device/single-node default + non-prescriptive multi-pod Web scale-out (PostgreSQL/MySQL/MSSQL, pluggable `ext/cache`, vendor-neutral `ext/pave/pubsub_backplane`, S3/R2 uploads), `/healthz`/`/readyz`/Prometheus `/metrics` RED histograms, `ext/log` & `ext/otel`, zero-socket in-process controller testing (`ext/pave/testing`), `terrane dev`, and native deployment.

### Pave Desktop & Mobile
- **[[Pave Desktop & Mobile|Pave-Desktop]]** — Zero-Electron Linux/macOS/Windows desktop apps over `ffi/pave_desktop/app`, OS WebViews (`WebKitGTK`, `WKWebView`, `WebView2`), bounded native event ring, pure Z3-verified D-Bus `StatusNotifierItem` + `DBusMenu` tray, live OS theme sync, declarative `## App` manifests, built-in default Pave SVG/ICO icons, `terrane init --desktop`, `terrane bundle` / `terrane install`, `examples/host_telemetry`, and Pave Mobile (iOS/Android).

---

## Quick Start & Agent-Assisted Setup (`terrane init --pave` / `--api`)

Terrane ships two Pave project generators out of the box (`--pave` is an alias for `--web`), both bundling `.mcp.json`, a Pave-aware `AGENTS.md`, **`.agents/skills/pave-architect/SKILL.md`**, pre-wired `/healthz` + `/readyz` + Prometheus `/metrics` (`ext/pave/ops`), and a zero-socket `tests/app_suite.trn.v.md` (`ext/pave/testing`):

```bash
# Full-stack HATEOAS web app (views/, assets/, 422 FormErrors, ops endpoints, tests/, pave-architect skill)
terrane init my-web-app --pave
cd my-web-app
terrane verify .
terrane test .
terrane dev . -- --port 8080

# High-performance JSON REST API (:id:int routing, 405 Allow, RFC 9457 problem+json, ops endpoints, tests/, pave-architect skill)
terrane init my-api --api
cd my-api
terrane verify .
terrane test .
terrane run . -- --port 8080
```

When you open the scaffolded project in your coding agent, the bundled **`pave-architect`** skill interviews you about persistence (SQLite/Postgres/MySQL/MSSQL/Mongo/Redis), caching (`ext/cache`), auth (Sessions+CSRF, JWT, Google/OIDC, Entra, CEL RBAC), realtime SSE/WS, and OpenTelemetry, then calls MCP oracle tools **`terrane_pave_plan`** (generating the least-privilege permissions, dependencies, middleware stack, and secret-file conventions) and **`terrane_pave_audit`** (verifying permission hygiene, CSRF coverage, ops routes, secret safety, and tests before shipping).

### Standard Pave Plate Layout

```text
my_app/
├── _plate.trn.v.md          # Permissions ceiling, ## Assets, ## Dependencies, ## Entrypoint, ## Limits
├── main.trn.v.md            # Human-authored server specification
├── .trn/                    # Agent-authored .trn implementation (collapsed in PR diffs)
│   └── main.trn
├── views/                   # Compile-time verified HTML, XML, RSS, SVG, JSON, or text templates
│   ├── layout.html          # Base layout (@yield('title'), @yield('body'), @include('nav.html'))
│   ├── nav.html             # Reusable partial
│   └── index.html           # @extends('layout.html') + @slot(...) + @each(...)
├── assets/                  # Static files mounted by ## Assets (BLAKE3-fingerprinted at compile time)
│   ├── app.css
│   └── icons/
├── client/                  # Optional browser Wasm modules (Only: alloc, dom) embedded via @wasm('app')
│   └── app.trn.v.md
└── tests/                   # Native unit & zero-socket controller tests (terrane test)
    └── app_suite.trn.v.md
```

---

## The 95% / 5% Pave Way: HATEOAS + Light-DOM Web Components (`ext/pave/components`)

Pave splits frontend interactivity cleanly along a **95% / 5% rule**:

- **95% of UI** is server-rendered compile-time HTML/SVG (`views/*.{html,svg}`) updated declaratively via `ext/pave/client` HATEOAS (`pave-get`, `pave-post`, `pave-swap="morph"`, `pave-sse`) with inline Lucide SVG icons and the built-in default Pave SVG favicon (`/favicon.svg` + `/favicon.ico`).
- **5% of UI**—instant local client interactions and browser APIs that do not belong in server round-trips—uses **Light-DOM ("HTML") Web Components** via `ext/pave/components` (or your own custom Light-DOM elements, optionally backed by a `client/*.trn.v.md` `@wasm` island):
  - **`<pave-copy value="...">`** (or `target="#sel"`) — One-click clipboard copy with temporary `data-copied="true"` feedback and `pave:copied` event.
  - **`<pave-dialog id="...">`** — Native `<dialog>` modal controller (`showModal()`, Escape/backdrop close, `[data-pave-dialog-open]` / `[data-pave-close]`, and server `Pave-Trigger: pave:dialog:open:<id>`).
  - **`<pave-toast timeout="4000">`** — Auto-dismissing `role="status"` toast/flash item (pauses on hover/focus, pairs with `ext/pave/flash` and `pave-swap-oob`).
  - **`<pave-tabs>`** — Keyboard-accessible (`ArrowLeft`/`ArrowRight`/`Home`/`End`, ARIA roles) instant tab switcher over standard SSR HTML with optional `sync-hash`.
  - **`<pave-hotkey key="mod+k" target="#search" action="focus">`** — Declarative keyboard shortcuts (focus, click, open dialog, or dispatch `window.paveSend(...)` on Pave Desktop) that automatically ignore typing inside form fields.

Because every component lives in the **Light DOM** (no Shadow DOM CSS walls), it renders meaningfully before JS runs, inherits page CSS and live dark/light tokens automatically, plays cleanly with `<form>` and `pave-swap="morph"` (mark stateful subtrees `pave-preserve` or `pave-preserve="children"`), and works identically across **Pave (Web)** and **Pave Desktop**.

---

## Architecture & One-Way Layering

Pave obeys Terrane's strict unidirectional layering between unopinionated `plates/std/` primitives and opinionated `plates/ext/` frameworks (enforced mechanically in CI):

```text
  your_app/views/*.html + assets/* + client/*.trn.v.md
                │  (synthesized & Z3-verified at compile time)
                ▼
         plates/ext/pave/       ◄── Pave framework (routing, forms, flash, guard, pubsub, ops, testing, client)
                │
                ▼
         plates/ext/http/       ◄── Zero-alloc multi-core HTTP/1.1 runtime (ext/http/app), SSE, WebSockets, TLS
                │
                ▼
         plates/std/            ◄── Pure primitives (std/html, std/http, std/json, std/crypto, std/net, std/fs)
```

Every `ext/pave/*` module declares the tightest possible `## Permissions` ceiling so you only pay for (and grant capability for) what your app actually imports:

| Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/pave/router` | `alloc` | Zero-alloc typed `:param` / `:id:int` / `*wildcard` matching, route groups, `url_for_*`, `Accept` negotiation, RFC 9457 `problem+json`, `405 Allow` |
| `ext/pave/app` | `alloc, net` | Zero-alloc bridge composing views (`res_html_sb`), routing, `422` swaps, smart redirects, RFC 9457 errors, and `/__dev/boot` onto `ext/http/app` |
| `ext/pave/page` | `alloc` | Envelope helpers (`html_ok`, `partial_ok`, `xml_ok`, `rss_ok`, `page_or_partial`, `redirect_see_other`, `redirect_smart`, `query_or`, `form_or`) |
| `ext/pave/forms` | `alloc` | Structured `FormErrors` (`422` HTML & RFC 9457 JSON) and zero-copy streaming RFC 7578 `multipart/form-data` parser |
| `ext/pave/flash` | `alloc, rng` | One-shot ChaCha20-Poly1305 AEAD flash cookies (`__pave_flash`) with consume-on-read and XSS-safe HTML rendering |
| `ext/pave/guard` | `alloc, rng, net` | Encrypted sessions, key rotation, CSRF tags & guard, strict CSP nonces, `require_session`, `require_cel_policy`, and Argon2id/PBKDF2 KDF |
| `ext/pave/oidc` | `alloc, clock, fs, net, rng` | Reusable Google / custom OIDC login controllers (`oidc_google`, `oidc_start_login`, `oidc_handle_callback` with TTL-cached JWKS, `oidc_logout`, `oidc_check_session`, `oidc_handle_me`) |
| `ext/pave/pubsub` | `alloc, clock, fs, net, rng` | Bounded in-process topic `PubSubHub` for SSE & WebSocket fan-out, dead-socket reaping, and 1-line `res_upgrade_ws_app` |
| `ext/pave/ops` | `alloc, net` | Built-in `GET /healthz`, `GET /readyz`, and Prometheus `GET /metrics` mounts (`OpsMetrics`, `handle_ops_routes`) |
| `ext/pave/testing` | `alloc, async, clock, fs, io, net, rng` | Zero-socket in-process controller test harness (`test_request`, `test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`) |
| `ext/pave/hyper` | `alloc` | `Pave-*` header helpers and embedded zero-CDN Wasm client (`pave_client_script_tag`, `pave_client_script_tag_nonce`) |
| `ext/pave/client` | `alloc, dom` | Z3-verified browser WebAssembly HATEOAS runtime (`morph`, View Transitions, OOB, `FormData`, auto-CSRF, `pave-boost`, `popstate`) |
| `ext/pave/attrs` | `alloc` | Z3-verified `pave-*` attribute builders over `std/html/builder::HtmlBuilder` with cross-plate `in_open_tag == 1` invariants |
| `ext/pave/static` | `alloc, fs, net` | Capability-confined disk static asset server (`ETag`/`304`, `206` byte ranges, Z3-proved traversal rejection, `sendfile`) |
| `ext/pave/dev` | `alloc` | `terrane dev` browser live-reload endpoint (`/__dev/boot`) and polling snippet |

---

## Flagship Reference Applications

- **[`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes)** — Full-stack **Pave + SQLite + Google OAuth 2.0 / OIDC + CLI + JSON API** app pairing `ext/http/app`, `ext/pave/{app,router,hyper,oidc}`, `views/*.html`, fingerprinted `assets/`, `422` validation swaps, `pave-indicator`, `pave-transition`, and embedded SQLite 3.55.0 in one native binary.
- **[`examples/host_telemetry/`](https://github.com/bradwestness/terrane/tree/main/examples/host_telemetry)** — **Pave Desktop** cross-platform hardware monitor (~159 KB) built on `ffi/pave_desktop/app`, pairing a Z3-proved `Only: alloc` hysteresis alert core + adaptive SVG sparklines + flicker-free WebView updates + JS CSV export action with a zero-dependency Linux D-Bus SNI tray, hide-to-tray on close, live OS theme sync, Keychain, and SQLite export.
- **[`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather)** — 7-day Open-Meteo dashboard using HTML + strict XML RSS 2.0 views, `ext/pave/router`, `ext/http/{client,middleware,server}`, and `ext/storage/cache`.
- **[`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot)** — Polyglot full-text search UI pairing a BLAKE3-pinned Rust `## Wasm` search engine (`fst` + Snowball + BM25) with live Pave HATEOAS search-as-you-type.
- **[`examples/skypulse/`](https://github.com/bradwestness/terrane/tree/main/examples/skypulse)** — Real-time Bluesky Jetstream firehose (`wss://` TLS 1.3 + SSE) with isomorphic `client/radar.trn.v.md` and bidirectional `client/cloud.trn.v.md` ↔ Three.js 3D word cloud.
- **[`examples/peercall/`](https://github.com/bradwestness/terrane/tree/main/examples/peercall)** — Installable PWA + 1:1 WebRTC video/audio app built with `ext/browser/{pwa,device}`.

---

**Next:** [[Routing, Controllers & Negotiation|Pave-Routing-and-Requests]] · [[Pave Desktop & Mobile|Pave-Desktop]]
