# ext/log/sampler

Pure, Z3-verified duplicate-error rate limiter (`LogSampler`) and scoped child-logger context
(`ScopedFields`, `Only: alloc`) carrying persistent structured JSON fields, W3C `TraceCtx`, and
request IDs across log calls without extra heap allocations or `io` permissions.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Construct a `ScopedFields` per request with `scoped_with_trace` + `scoped_with_str`/`scoped_with_int` and pass it to `ext/log/logger::{logger_info_scoped, logger_warn_scoped, logger_error_scoped, logger_error_sampled}`.
- Guard noisy error paths with `log_sampler_new(max_per_window, window_ms, max_keys)` so storms are rate-limited and `suppressed_count` is automatically emitted on recovery.

## Behavior

### `log_sampler_new(max_per_window: int, window_ms: int, max_keys: int) -> LogSampler`

Allocates a bounded fixed-capacity `LogSampler` emitting at most `max_per_window` (`1..=10000`)
logs per key per `window_ms` (`100..=3600000`) across up to `max_keys` (`64` or `256`) tracked
error keys.

- Returns `1 <= result.max_per_window <= 10000 and 100 <= result.window_ms <= 3600000 and 1 <= result.max_keys <= 256`

### `log_sampler_allow(s: LogSampler, key: bytes, now_ms: int) -> SampleDecision`

Checks whether a log event identified by `key` at timestamp `now_ms >= 0` should be emitted.
Returns `SampleDecision { emit, suppressed_since_last }`, resetting the per-key suppressed counter
whenever an emission is allowed in a fresh window.

- Returns `result.suppressed_since_last >= 0`

### `log_sampler_suppressed_total(s: LogSampler) -> int`

Returns the cumulative count of suppressed duplicate log events across all keys (`>= 0`).

- Returns `result >= 0`
- Unchecked: `reads cumulative suppressed counter from LogSampler stats buffer; verified in log_v1_2_suite`

### `scoped_new() -> ScopedFields`

Creates an empty `ScopedFields` with no bound JSON fields, empty `TraceCtx`, and empty `req_id`.

- Returns `len(result.fields_json) == 0`

### `scoped_with_str(sf: ScopedFields, key: bytes, val: bytes) -> ScopedFields`

Returns a child `ScopedFields` with JSON-escaped string field `"<key>":"<val>"` appended.

- Returns `len(result.fields_json) >= len(sf.fields_json)`

### `scoped_with_int(sf: ScopedFields, key: bytes, val: int) -> ScopedFields`

Returns a child `ScopedFields` with integer field `"<key>":<val>` appended.

- Returns `len(result.fields_json) >= len(sf.fields_json)`

### `scoped_with_trace(sf: ScopedFields, trace: ext/otel/context::TraceCtx, req_id: bytes) -> ScopedFields`

Returns a child `ScopedFields` bound to W3C `TraceCtx` `trace` and request ID `req_id`.

- Returns `len(result.req_id) == len(req_id)`

### `scoped_merge_fields(sf: ScopedFields, extra_json: bytes) -> bytes`

Merges `sf.fields_json` and optional per-call JSON object `extra_json` (`"{...}"`) into a single
RFC 8259 JSON object string (or `""` if both are empty).

- Returns `len(result) >= 0`
- Unchecked: `merges scoped and per-call JSON object fields; verified in log_v1_2_suite`
