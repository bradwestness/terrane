# ext/pave

**Pave** — the paved path for building 100% Terrane, compile-time verified HATEOAS web applications
(server + browser WebAssembly, zero third-party JS).

Composes Terrane's compile-time verified multi-format templates (`views/*.{html,xml,rss,atom,svg,txt,md,json}`),
BLAKE3-fingerprinted static asset bundles (`## Assets`), pure HTML5 (`std/html`), pure HTTP
(`std/http`), and Terrane's browser WebAssembly runtime (`ext/browser`) into an ergonomic, Z3-verified
hypermedia web framework:
- `ext/pave/page` — HTML, partial, XML/RSS responses, automatic full-vs-partial rendering (`page_or_partial`), safe redirects (`redirect_see_other`, `redirect_smart`), and query/form/path helpers
- `ext/pave/hyper` — Pave HATEOAS request/response headers (`Pave-Request`, `Pave-Redirect`, `Pave-Push-Url`, etc.) plus the embedded verified Terrane Wasm HATEOAS client (`pave_client_script_tag`, `pave_client_wasm_response`)
- `ext/pave/client` (`Only: alloc, dom`) — Z3-verified Terrane WebAssembly HATEOAS browser driver handling declarative `pave-*` clicks, forms, debounced triggers, `fetch`, DOM/OOB swaps, and history updates
- `ext/pave/attrs` — Z3-verified `pave-*` HATEOAS & SSE attribute builders extending `std/html/builder::HtmlBuilder` with cross-plate `## Invariants`
- `ext/pave/dev` — `terrane dev` browser live-reload endpoint and script helpers (`/__dev/boot`)
- `ext/pave/static` (`Only: alloc, fs, net`) — capability-confined runtime disk static asset server with Z3-proved path-traversal rejection, weak BLAKE3 `ETag`/`304`, and `206 Partial Content` byte-range streaming

## Permissions
- Only: `alloc, fs, net, dom`

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
