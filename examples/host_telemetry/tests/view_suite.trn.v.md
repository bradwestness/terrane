# host_telemetry/tests/view_suite

Pure unit tests verifying `host_telemetry/views/dashboard`, `host_telemetry/views/partials/metrics`,
and `host_telemetry/core` without touching OS FFI.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/pave` (allow: `alloc`)
- `host_telemetry` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_compiled_dashboard_and_metrics_views() -> bool`

Verifies that `views/dashboard.html` and `views/partials/metrics.html` auto-escape text parameters,
emit declarative `pave-action="export-csv"` and Light-DOM `<pave-copy>`/`<pave-hotkey>` tags, and
compose cleanly with `ext/pave/webview::webview_swap_js`.
