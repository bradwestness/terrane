# ext/weir/ui

Zero-Node **Pave Control-Plane Dashboard & SSE Renderer** (`ext/weir/ui`, `Only: alloc`) for live
`ext/weir/runtime::WeirEngine` instances. Renders semantic HTML5 dashboards with inline Lucide SVG
icons, live stock utilization meters, damping valve gate badges, global conservation status,
Mermaid topology views, `text/event-stream` SSE frames, and ready-to-write HTTP/1.1 responses for
`/`, `/partials/stocks`, `/api/snapshot`, `/api/topology`, `/api/mermaid`, and `/events`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Serve a live Weir control-plane dashboard over `ext/http/app` or `std/http/serve` using `ui_http_response(path, title, eng)` or compose `ui_metrics_partial_html(eng)` and `ui_sse_snapshot_frame(eng)` into an existing Pave app.

## Behavior

### `ui_metrics_partial_html(eng: ext/weir/runtime::WeirEngine) -> bytes`
Renders the Pave-swappable HTML fragment (`<section id="weir-live">...</section>`) showing live
conservation status, totals, stock level bars, and damping valve gate badges with inline Lucide
SVG icons.
- Returns `len(result) >= 20`
- Unchecked: `HTML fragment builder; covered by ext/weir unit tests`

### `ui_dashboard_html(title: bytes, eng: ext/weir/runtime::WeirEngine) -> bytes`
Renders a complete, self-contained, zero-Node HTML5 control-plane dashboard with inline CSS,
inline Lucide SVG icons, Mermaid topology panel, live stock/gate cards, and native browser
`EventSource('/events')` SSE live updates.
- Returns `len(result) >= 64`
- Unchecked: `HTML5 dashboard builder; covered by ext/weir unit tests`

### `ui_sse_snapshot_frame(eng: ext/weir/runtime::WeirEngine) -> bytes`
Formats a standards-compliant `text/event-stream` SSE frame (`event: weir\ndata: <json>\n\n`).
- Returns `len(result) >= 20`
- Unchecked: `SSE frame formatter; covered by ext/weir unit tests`

### `ui_prometheus_metrics(eng: ext/weir/runtime::WeirEngine) -> bytes`
Renders Weir conservation, flow totals, gate flip counts, and per-stock levels in Prometheus /
OpenMetrics text exposition format (suitable for scraping at `/metrics`).
- Returns `len(result) >= 32`
- Unchecked: `Prometheus text formatter; covered by ext/weir unit tests`

### `ui_http_response(path: bytes, title: bytes, eng: ext/weir/runtime::WeirEngine) -> bytes`
Dispatches a control-plane HTTP GET `path` (`/`, `/partials/stocks`, `/api/snapshot`,
`/api/topology`, `/api/mermaid`, `/events`, `/metrics`) and returns a complete wire-ready HTTP/1.1
response buffer (`HTTP/1.1 200 OK ...` or `404 Not Found`).
- Returns `len(result) >= 32`
- Unchecked: `HTTP/1.1 control-plane dispatcher; covered by ext/weir unit tests`
