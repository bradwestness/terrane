# ext/pave/tests/pubsub_backplane_suite

Pure unit tests verifying transport-agnostic `ext/pave/pubsub_backplane` SSE and WebSocket JSON
round-trips, HTML/quote escaping, self-origin loop suppression, and malformed envelope rejection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/pave` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_pubsub_backplane_sse_ws_and_loop_suppression() -> bool`
Verifies `ps_bp_encode_sse`, `ps_bp_encode_ws`, `ps_bp_decode`, `ps_bp_should_apply` self-origin
suppression vs peer acceptance, and fail-closed rejection of invalid/oversized envelopes.
