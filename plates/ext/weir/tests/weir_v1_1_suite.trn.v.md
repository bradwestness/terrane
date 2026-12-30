# ext/weir/tests/weir_v1_1_suite

Pure `Only: alloc` unit test suite covering Weir v1.1 batteries:
- Bounded Dead-Letter Queue ring capture, eviction, JSON listing, and single/oldest replay (`ext/weir/dlq`)
- Bounded TTL inbound idempotency & deduplication guard (`ext/weir/dedup`)
- Conservation-preserving stock checkpoint restore (`engine_restore_stock`, `engine_restore_snapshot_json`)
- Ops-grade Control-Plane panel HTML (`ui_ops_panel_html`) with Lucide SVG icons and DLQ replay action

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_dlq_ring_capture_json_and_replay() -> bool`

Verifies bounded `WeirDlq` capture, ring eviction when capacity is exceeded, RFC 8259 JSON export,
`dlq_take_by_id`, and `dlq_pop_oldest`.

### `test_dedup_ttl_window_and_expiry() -> bool`

Verifies `WeirDedup` accepts fresh keys, drops duplicates within `ttl_ms`, re-accepts after TTL
expiry, and always accepts empty keys.

### `test_engine_checkpoint_restore_and_ops_ui() -> bool`

Verifies `engine_restore_stock`, `engine_restore_snapshot_json` (preserving `engine_is_conserved`
and updating damping valve gates), and `ui_ops_panel_html` rendering.
