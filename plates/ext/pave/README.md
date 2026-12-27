# Pave (`plates/ext/pave/`)

**Pave** is Terrane's three-pronged HTML/SVG/WebView application framework family—**Pave (Web)** (`plates/ext/pave/`, 100% `ffi`-free), **Pave Desktop** (`plates/ffi/pave_desktop/` + `plates/ffi/*` OS WebViews & D-Bus SNI tray), and **Pave Mobile** (`plates/ffi/pave_mobile/` iOS/Android WebView roadmap)—sharing one Z3-verified `Only: alloc` core and compile-time `views/*.html` with zero Node.js, zero npm, and zero Electron (see [terrane.westness.cc/pave.html](https://terrane.westness.cc/pave.html)).

Scaffold an agent-assisted Pave web app or JSON API in one command (bundles `.agents/skills/pave-architect/SKILL.md`, `.mcp.json` with `terrane_pave_plan` & `terrane_pave_audit`, pre-wired `/healthz`/`/readyz`/`/metrics`, and starter zero-socket `tests/app_suite.trn.v.md`):

```bash
terrane init my-app --pave   # or --web / --api
cd my-app && terrane verify . && terrane test . && terrane dev . -- --port 8080
```

`plates/ext/pave/` pairs Terrane's compile-time verified multi-format templates (`views/*.{html,xml,rss,atom,svg,txt,md,json}`) and BLAKE3-fingerprinted static assets (`## Assets`) with 15 focused, Z3-verified modules:

| Module | Purpose |
| :--- | :--- |
| [`page.trn.v.md`](page.trn.v.md) | `html_ok`, `partial_ok`, `xml_ok`, `rss_ok`, `page_or_partial`, `redirect_see_other`, `redirect_smart`, `route_path`, `query_or`, `form_or` |
| [`router.trn.v.md`](router.trn.v.md) | Zero-allocation typed multi-param URL routing (`:param`, `:id:int`, `*wildcard`), route groups, reverse URL formatting (`url_for_*`), `Accept` negotiation, `405 Allow`, and RFC 9457 `application/problem+json` |
| [`app.trn.v.md`](app.trn.v.md) | Zero-allocation bridge composing Pave views (`res_html_sb`), typed routing, HATEOAS headers, smart redirects, RFC 9457 errors, and `/__dev/boot` + `/favicon.ico` directly onto `ext/http/app` |
| [`forms.trn.v.md`](forms.trn.v.md) | Structured `FormErrors` validation (`422` HTML & RFC 9457 JSON field errors) and reusable zero-copy streaming RFC 7578 `multipart/form-data` parser |
| [`flash.trn.v.md`](flash.trn.v.md) | One-shot AEAD-encrypted flash cookies (`__pave_flash`) built on `ext/auth/session` with consume-on-read and XSS-safe HTML rendering |
| [`guard.trn.v.md`](guard.trn.v.md) | Zero-boilerplate session, CSRF (`<meta name="csrf-token">` auto-injected by `ext/pave/client`), strict CSP nonce helpers (`csp_nonce`, `csp_header_with_nonce`), CEL policy route guards (`require_session`, `require_csrf`, `require_cel_policy`), and CSPRNG-salted PBKDF2 / Argon2id password KDF |
| [`oidc.trn.v.md`](oidc.trn.v.md) | Reusable OAuth 2.0 / OIDC login controllers (`oidc_google`, `oidc_with_endpoints`, `oidc_start_login`, `oidc_handle_callback` with arena-safe TTL-cached JWKS, `oidc_logout`, `oidc_check_session`, `oidc_handle_me`) |
| [`pubsub.trn.v.md`](pubsub.trn.v.md) | Bounded in-process topic PubSub hub (`PubSubHub`) fanning out Server-Sent Events and RFC 6455 WebSocket text frames with dead-socket reaping plus 1-line `res_upgrade_ws_app` over `ext/http/app` |
| [`ops.trn.v.md`](ops.trn.v.md) | Built-in `/healthz`, `/readyz`, and Prometheus `/metrics` route mounts (`handle_ops_routes`, `OpsMetrics`) |
| [`testing.trn.v.md`](testing.trn.v.md) | Zero-socket in-process controller test harness (`test_request`, `test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`) exercising `ext/http/app::AppHandler` directly in memory |
| [`hyper.trn.v.md`](hyper.trn.v.md) | Pave HATEOAS request/response headers (`is_pave_request`, `pave_redirect`, `pave_with_push_url`, etc.) and embedded zero-CDN Terrane Wasm client (`pave_client_script_tag`, `pave_client_script_tag_nonce`) |
| [`client.trn.v.md`](client.trn.v.md) | Z3-verified `Only: alloc, dom` Terrane WebAssembly HATEOAS browser driver (`~27 KB`) handling `pave-*` clicks/forms, `pave-boost`, `pave-indicator`, double-submit prevention, `FormData` uploads, keyed DOM `morph`, `startViewTransition`, `422` validation swaps, `popstate` restore, OOB/SSE, and `Pave-*` response headers |
| [`attrs.trn.v.md`](attrs.trn.v.md) | Z3-verified `pave-*` HATEOAS & SSE attribute builders over `std/html/builder::HtmlBuilder` with cross-plate `## Invariants` |
| [`dev.trn.v.md`](dev.trn.v.md) | `terrane dev` browser live-reload endpoint (`/__dev/boot`) and reload script helpers |
| [`static.trn.v.md`](static.trn.v.md) | Capability-confined runtime disk static asset server (`ETag`/`304`, `206` byte ranges, Z3-proved path-traversal rejection) |

## Documentation & Examples

- **Pave Topic Guides:**
  - [Pave Family Overview & Web Quick Start](../../../docs/Pave-Web-Framework.md)
  - [Pave Desktop & Mobile](../../../docs/Pave-Desktop.md)
  - [Routing, Controllers & Negotiation](../../../docs/Pave-Routing-and-Requests.md)
  - [Views, Layouts & Templates](../../../docs/Pave-Views-and-Templates.md)
  - [Static Assets & Streaming](../../../docs/Pave-Assets-and-Static-Files.md)
  - [HATEOAS & Browser Wasm](../../../docs/Pave-HATEOAS-and-Browser-Wasm.md)
  - [Forms, Data Binding & Flash](../../../docs/Pave-Forms-Data-Binding-and-Flash.md)
  - [Auth, Sessions, CSRF & Policies](../../../docs/Pave-Auth-Security-and-Policies.md)
  - [Real-Time SSE, WebSockets & PubSub](../../../docs/Pave-Realtime-SSE-and-WebSockets.md)
  - [Persistence, Observability & Testing](../../../docs/Pave-Data-Persistence-Observability-and-Testing.md)
- **Full-Stack Notes App (Pave + SQLite + Google OAuth/OIDC + CLI + JSON API):** [`examples/notes/`](../../../examples/notes/) (`views/*.html` + `assets/` + `ext/pave/{app,router,hyper,oidc}` + embedded SQLite 3.55.0 + JSON REST API + CLI)
- **Pave Desktop Monitor:** [`examples/host_telemetry/`](../../../examples/host_telemetry/) (~159 KB zero-Electron Linux/macOS/Windows tray + WebView monitor built on `ffi/pave_desktop/app` with D-Bus SNI tray, hide-to-tray, WebView CSV export & live OS theme sync)
- **Polyglot Full-Text Search UI:** [`examples/polyglot/`](../../../examples/polyglot/) (`views/*.html` + `assets/` + AOT-compiled Rust `fst` + Snowball + BM25 search engine)
- **Weather Dashboard:** [`examples/weather/`](../../../examples/weather/) (`views/*.{html,xml}` + `assets/` + `ext/pave/{page,hyper,dev}` + `ext/http/{client,middleware,server}` + `ext/storage/cache`)
- **SkyPulse Live Bluesky Radar + 3D Word Cloud:** [`examples/skypulse/`](../../../examples/skypulse/) (`wss://` TLS 1.3 + SSE + isomorphic `radar.wasm` + bidirectional `cloud.wasm` ↔ Three.js 3D word cloud)

## Verify & Test

```bash
terrane verify plates/ext/pave
terrane test plates/ext/pave
```
