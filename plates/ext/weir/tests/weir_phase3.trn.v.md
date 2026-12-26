# ext/weir/tests/weir_phase3

Unit tests for Weir Phase 3 (`ext/weir/{runtime,ui}`): live `WeirEngine` signal routing,
damped valve backpressure shedding to DLQ, stock draining into sinks, live conservation checks,
RFC 8259 snapshot & connector envelopes, SQL snapshot DDL/INSERT generation, and zero-Node
Pave control-plane HTML/partial/SSE/HTTP responses.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_runtime_live_engine_backpressure_and_conservation() -> bool`
Verifies `engine_new`, `engine_apply_signal_route`, automatic valve trip to `GATE_CLOSED` on
feedback stock high watermark, burst shedding to DLQ, `engine_drain_stock` recovery, exact live
conservation (`engine_is_conserved`), JSON snapshot/envelope, and SQL snapshot DDL/INSERT.

### `test_ui_dashboard_partial_sse_and_http_routes() -> bool`
Verifies `ui_dashboard_html` (with inline Lucide SVG icons, `/simulate` tab link, and
`EventSource('/events')`), `ui_simulate_html`, `ui_metrics_partial_html`, `ui_sse_snapshot_frame`,
and `ui_http_response` across `/`, `/simulate?ticks=20&inflow=80`, `/api/simulate?ticks=10&inflow=40`,
`/partials/stocks`, `/api/snapshot`, `/api/topology`, `/api/mermaid`, `/events`, and `404`.
