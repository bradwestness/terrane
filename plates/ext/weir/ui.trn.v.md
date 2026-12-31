# ext/weir/ui

Zero-Node **Pave Control-Plane Dashboard & SSE Renderer** (`ext/weir/ui`, `Only: alloc`) for live
`ext/weir/runtime::WeirEngine` instances. Renders semantic HTML5 dashboards with inline Lucide SVG
icons, live stock utilization meters, damping valve gate badges, global conservation status,
Mermaid topology views, an interactive `/simulate` "What-If" burst simulator, `text/event-stream`
SSE frames, and ready-to-write HTTP/1.1 responses for `/`, `/simulate`, `/api/simulate`,
`/partials/stocks`, `/api/snapshot`, `/api/topology`, `/api/mermaid`, `/events`, and `/metrics`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/sim` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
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

### `ui_simulate_html(title: bytes, eng: ext/weir/runtime::WeirEngine, ticks: int, inflow: int) -> bytes`
Renders the zero-Node interactive **"What-If" Simulator** HTML5 panel (`/simulate`), executing
`ext/weir/sim::sim_run_constant` in-process for `ticks` (`1..=1000`, default `20`) and `inflow`
(`0..=1000000`, default `120`) and displaying conservation status, DLQ shed percentage, gate
flips, per-stock peak utilization meters, burst presets, and a copyable CLI command.
- Returns `len(result) >= 64`
- Unchecked: `HTML5 simulator panel builder; covered by ext/weir unit tests`

### `ui_http_response(path: bytes, title: bytes, eng: ext/weir/runtime::WeirEngine) -> bytes`
Dispatches a control-plane HTTP GET `path` (preserving optional `?ticks=N&inflow=M` query params)
across `/`, `/simulate`, `/api/simulate`, `/partials/stocks`, `/api/snapshot`, `/api/topology`,
`/api/mermaid`, `/events`, and `/metrics`, returning a complete wire-ready HTTP/1.1 response buffer
(`HTTP/1.1 200 OK ...` or `404 Not Found`).
- Returns `len(result) >= 32`
- Unchecked: `HTTP/1.1 control-plane dispatcher; covered by ext/weir unit tests`

### `ui_ops_panel_html(workers_json: bytes, dlq_len: int, dedup_dropped: int) -> bytes`
Renders an ops-grade Control-Plane HTML section (`<section id="weir-ops">...</section>`) showing
live host readiness/degraded status, active DLQ depth with a Replay All action (`POST
/api/dlq/replay-all`), deduplicated event count, and worker/sink circuit-breaker summary cards
with inline Lucide SVG status icons.
- Returns `len(result) >= 32`
- Unchecked: `HTML ops panel fragment builder; covered by ext/weir unit tests`

### `ui_topology_svg(eng: ext/weir/runtime::WeirEngine) -> bytes`
Renders a live, zero-dependency color-coded inline `<svg id="weir-topology-svg">` diagram of
`eng.graph` organized by tier (`SIGNAL` -> `VALVE` -> `STOCK` -> `SINK`/`DLQ`) with green/amber/red
live utilization and gate-state coloring and directed flow/feedback/DLQ arrows.
- Returns `len(result) >= 32`
- Unchecked: `inline SVG topology renderer; covered by ext/weir unit tests`

### `ui_ops_panel_v2_html(workers_json: bytes, dlq_json: bytes, dedup_dropped: int) -> bytes`
Renders the Ops Console v2 section (`<section id="weir-ops">...</section>`) with live host status
badges, worker pause/resume controls, sink breaker reset controls, a live DLQ inspector table
(ID, signal, key, reason, payload preview, per-row Replay & Discard actions), and an interactive
Send Test Event panel (`POST /api/inject`).
- Returns `len(result) >= 32`
- Unchecked: `HTML Ops Console v2 panel builder; covered by ext/weir unit tests`

### `ui_simulate_curve_html(title: bytes, eng: ext/weir/runtime::WeirEngine, ticks: int, inflow: int, curve_kind: int, outage_start: int, outage_end: int) -> bytes`
Renders the multi-curve What-If Simulator HTML5 page (`/simulate`) supporting `constant`,
`step burst`, `ramp`, and `sine` inflow schedules, optional downstream sink-outage windows
`[outage_start, outage_end)`, and side-by-side damped vs undamped A/B comparison.
- Returns `len(result) >= 64`
- Unchecked: `HTML5 multi-curve simulator builder; covered by ext/weir unit tests`
