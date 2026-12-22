# ext/pave

**Pave** — the paved path for building compile-time verified Terrane web applications.

Composes Terrane's compile-time verified multi-format templates (`views/*.{html,xml,rss,atom,svg,txt,md,json}`),
BLAKE3-fingerprinted static asset bundles (`## Assets`), pure HTML5 (`std/html`), and pure HTTP
(`std/http`) into an ergonomic, Z3-verified MVC / hypermedia web framework:
- `ext/pave/page` — HTML, partial, XML/RSS responses, automatic full-vs-partial rendering (`page_or_partial`), safe redirects (`redirect_see_other`, `redirect_smart`), and query/form/path helpers
- `ext/pave/hx` — HTMX request inspection (`is_hx_request`, `is_hx_boosted`, `hx_target_header`, `hx_trigger_id`) and safe `HX-*` response header helpers
- `ext/pave/attrs` — Z3-verified `hx-*` and HTMX SSE (`hx-ext`, `sse-connect`, `sse-swap`, `sse-close`) attribute builders extending `std/html/builder::HtmlBuilder` with cross-plate `## Invariants`
- `ext/pave/dev` — `terrane dev` browser live-reload endpoint and script helpers (`/__dev/boot`)
- `ext/pave/static` (`Only: alloc, fs, net`) — capability-confined runtime disk static asset server with Z3-proved path-traversal rejection, weak BLAKE3 `ETag`/`304`, and `206 Partial Content` byte-range streaming

## Permissions
- Only: `alloc, fs, net`

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
