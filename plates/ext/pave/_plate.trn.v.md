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
- `ext/pave/guard` (`Only: alloc, rng, net`) — zero-boilerplate session, CSRF (with `<meta name="csrf-token">` auto-injection in `ext/pave/client`), auth/CEL route guards (`require_session`, `require_csrf`, `require_cel_policy`), and CSPRNG-salted PBKDF2-SHA256 / Argon2id password KDF helpers
- `ext/pave/hyper` — Pave HATEOAS request/response headers (`Pave-Request`, `Pave-Redirect`, `Pave-Push-Url`, etc.) plus the embedded verified Terrane Wasm HATEOAS client (`pave_client_script_tag`, `pave_client_wasm_response`)
- `ext/pave/client` (`Only: alloc, dom`) — Z3-verified Terrane WebAssembly HATEOAS browser driver handling declarative `pave-*` clicks, forms, auto-injected `X-CSRF-Token`, debounced triggers, `fetch`, DOM/morph/OOB swaps, and history updates
- `ext/pave/attrs` — Z3-verified `pave-*` HATEOAS & SSE attribute builders extending `std/html/builder::HtmlBuilder` with cross-plate `## Invariants`
- `ext/pave/dev` — `terrane dev` browser live-reload endpoint and script helpers (`/__dev/boot`)
- `ext/pave/static` (`Only: alloc, fs, net`) — capability-confined runtime disk static asset server with Z3-proved path-traversal rejection, weak BLAKE3 `ETag`/`304`, and `206 Partial Content` byte-range streaming

## Permissions
- Only: `alloc, fs, net, dom, rng`

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
