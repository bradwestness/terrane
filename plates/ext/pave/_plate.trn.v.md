# ext/pave

**Pave** — the paved path for building 100% Terrane, compile-time verified HATEOAS web applications
(server + browser WebAssembly, zero third-party JS).

Composes Terrane's compile-time verified multi-format templates (`views/*.{html,xml,rss,atom,svg,txt,md,json}`),
BLAKE3-fingerprinted static asset bundles (`## Assets`), pure HTML5 (`std/html`), pure HTTP
(`std/http`), and Terrane's browser WebAssembly runtime (`ext/browser`) into an ergonomic, Z3-verified
hypermedia web framework:
- `ext/pave/page` — HTML, partial, XML/RSS responses, automatic full-vs-partial rendering (`page_or_partial`), safe redirects (`redirect_see_other`, `redirect_smart`), and query/form/path helpers
- `ext/pave/router` (`Only: alloc`) — zero-allocation typed multi-parameter URL router (`:param`, `:param:int`, `*wildcard`), route groups, reverse URL formatting (`url_for_*`), `Accept` negotiation, `405 Allow`, and RFC 9457 `application/problem+json`
- `ext/pave/app` (`Only: alloc, net`) — bridges Pave views (`render_<view>_into` onto `app::res_sb`), typed `ext/pave/router` matching, HATEOAS headers, smart redirects, RFC 9457 `problem+json`, and `/__dev/boot` + `/favicon.ico` directly onto `ext/http/app`
- `ext/pave/forms` (`Only: alloc`) — structured `FormErrors` validation (`422` HTML & RFC 9457 JSON field errors) and reusable zero-copy streaming `multipart/form-data` parser (`form_multipart_boundary`, `multipart_next`, `multipart_field`, `multipart_file`)
- `ext/pave/flash` (`Only: alloc, rng`) — one-shot authenticated-encrypted flash cookies (`__pave_flash`) built on `ext/auth/session` with automatic consume-and-clear helpers and XSS-safe HTML rendering
- `ext/pave/guard` (`Only: alloc, rng, net`) — zero-boilerplate session, CSRF (with `<meta name="csrf-token">` auto-injection in `ext/pave/client`), strict CSP nonce helpers, auth/CEL route guards (`require_session`, `require_csrf`, `require_cel_policy`), and CSPRNG-salted PBKDF2-SHA256 / Argon2id password KDF helpers
- `ext/pave/oidc` (`Only: alloc, clock, fs, net, rng`) — reusable OAuth 2.0 / OIDC login controllers (`oidc_google`, `oidc_with_endpoints`, `oidc_start_login`, `oidc_handle_callback` with TTL-cached JWKS + key-rotation refresh, `oidc_logout`, `oidc_check_session`, `oidc_handle_me`)
- `ext/pave/pubsub` (`Only: alloc, clock, fs, net, rng`) — bounded in-process topic PubSub hub (`PubSubHub`) fanning out Server-Sent Events and RFC 6455 WebSocket text frames with dead-socket reaping, 1-line `res_upgrade_ws_app`, and pluggable cross-pod `pubsub_apply_backplane`
- `ext/pave/pubsub_backplane` (`Only: alloc`) — transport-agnostic RFC 8259 JSON backplane codec & Z3-proved self-origin loop suppressor for scaling `ext/pave/pubsub` across pods over Postgres `LISTEN`/`NOTIFY`, NATS, Kafka, AMQP, or Redis/Valkey (zero broker lock-in)
- `ext/pave/ops` (`Only: alloc, net`) — built-in `/healthz`, `/readyz`, and Prometheus `/metrics` route mounts (`handle_ops_routes`, `OpsMetrics`)
- `ext/pave/dom` (`Only: alloc`) — pure-Terrane HTML/CSS selector matcher (`html_select_count`, `html_select_text`, `html_select_attr`) usable directly in `Only: alloc` `terrane test` view suites
- `ext/pave/testing` (`Only: alloc, async, clock, fs, io, net, rng`) — zero-socket in-process controller test harness (`test_request`, `test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`, `test_assert_status`, `test_select_count`, `test_select_text`, `test_select_attr`) exercising `ext/http/app::AppHandler` directly in memory
- `ext/pave/hyper` — Pave HATEOAS request/response headers (`Pave-Request`, `Pave-Redirect`, `Pave-Push-Url`, etc.) plus the embedded verified Terrane Wasm HATEOAS client (`pave_client_script_tag`, `pave_client_script_tag_nonce`)
- `ext/pave/client` (`Only: alloc, dom`) — Z3-verified Terrane WebAssembly HATEOAS browser driver handling declarative `pave-*` clicks, forms, auto-injected `X-CSRF-Token`, debounced triggers, `fetch`, DOM/morph/OOB swaps (`pave-preserve` / `pave-preserve="children"`), and history updates
- `ext/pave/components` (`Only: alloc`) — zero-dependency Light-DOM ("HTML") Web Components starter kit (`<pave-copy>`, `<pave-dialog>`, `<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>`) — the idiomatic Pave escape hatch for the 5% of instant local client interactions that do not belong in HATEOAS round-trips (works identically across Pave Web, Pave Desktop, and Pave Mobile)
- `ext/pave/webview` (`Only: alloc`) — pure zero-FFI WebView view-controller bridge shared by Pave Desktop and Pave Mobile (`webview_runtime_tags`, declarative `pave-action` click/form dispatch, flicker-free `webview_swap_js` / `webview_swap_outer_js` / `webview_set_text_js` honoring `pave-preserve`, `webview_theme_js`, and `webview_action_name` / `webview_action_payload`)
- `ext/pave/storage` (`Only: alloc, io, fs`) — cross-platform persistent app data directory resolver (`PAVE_DATA_DIR`, Linux `XDG_DATA_HOME`/`~/.local/share`, macOS `~/Library/Application Support`, Windows `%LOCALAPPDATA%`) ensuring SQLite DBs and media survive deploys, `terrane clean`, and app updates
- `ext/pave/attrs` — Z3-verified `pave-*` HATEOAS & SSE attribute builders extending `std/html/builder::HtmlBuilder` with cross-plate `## Invariants`
- `ext/pave/dev` — `terrane dev` browser live-reload endpoint (`/__dev/boot`) and local-only 404/500 route-table diagnostics page (`dev_error_page_html`)
- `ext/pave/uploads` (`Only: alloc, fs`) — hardened upload validator with magic-byte content sniffing (`upload_sniff_kind`), content-addressed BLAKE3 storage (`upload_save_file`), and pure-Terrane WebP image transcoding (`upload_save_image_webp`)
- `ext/pave/jobs` (`Only: alloc`) — lightweight bounded background job queue with retries, exponential backoff, periodic rescheduling, and dead-letter recovery (`JobQueue`)
- `ext/pave/static` (`Only: alloc, fs, net`) — capability-confined runtime disk static asset server with Z3-proved path-traversal rejection, weak BLAKE3 `ETag`/`304`, and `206 Partial Content` byte-range streaming

## Permissions
- Only: `alloc, async, io, clock, fs, net, dom, rng`

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000

## Guidance
- **The 95% / 5% Pave Way:** Use compile-time verified SSR `views/*.{html,xml,svg}` (`@extends`/`@slot`/`@yield`/`@include`/`@each`) + `## Assets` (BLAKE3 fingerprinting) + Pave HATEOAS (`pave-get`/`pave-post`/`pave-swap="morph"`/`pave-sse`) + `ext/pave/{app,router,forms,flash,guard,oidc,pubsub,ops,testing}` for **95% of UI**, and **Light-DOM ("HTML") Web Components** (`ext/pave/components` — `<pave-copy>`, `<pave-dialog>`, `<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>` — or custom Light-DOM elements optionally backed by `client/*.trn` `@wasm`) for the **5%** requiring instant local client state or browser APIs (never React/npm/ad-hoc global scripts).
- Keep `ext/pave/client` and `ext/pave/components` embedded zero-CDN via `pave_client_script_tag_nonce` + `pave_components_script_tag_nonce` (paired with `ext/pave/guard::csp_nonce`), and use `pave-preserve` / `pave-preserve="children"` to preserve stateful custom elements across parent fragment morphs.
- Write fast, deterministic controller tests with `ext/pave/testing` (`test_get`, `test_post_form`, `test_pave_post`) — zero sockets needed.
