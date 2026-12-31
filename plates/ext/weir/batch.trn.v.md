# ext/weir/batch

Conservation-preserving **Micro-Batch Sink Accumulator** (`WeirBatcher`, `Only: alloc`) for
Weir sinks that benefit from amortized batch writes (Postgres, ClickHouse, Kafka, StrataDB, S3).
Buffers incoming events and signals flush readiness when either `pending_count >= max_count` or
elapsed time since the oldest buffered item reaches `flush_interval_ms`, while proving exact
conservation (`total_pushed == pending_count + total_flushed` and
`total_units_in == pending_units + total_units_flushed`).

## Constants
- `BATCH_MAX_ITEMS = 256`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `WeirBatcher`: `1 <= max_count <= 256 and 1 <= flush_interval_ms <= 600000 and 0 <= pending_count <= 1000000 and 0 <= total_flushed <= 1000000000 and total_pushed == pending_count + total_flushed and 0 <= pending_units <= 1000000000000 and 0 <= total_units_flushed <= 1000000000000 and total_units_in == pending_units + total_units_flushed and (pending_count == 0 implies pending_units == 0) and flush_batches >= 0`

## Behavior

### `batch_new(max_count: int, flush_interval_ms: int) -> WeirBatcher`
Creates an empty `WeirBatcher` flushing on `clamp(max_count, 1, 256)` items or
`clamp(flush_interval_ms, 1, 600000)` ms elapsed since the first buffered event.
- Returns `1 <= result.max_count <= 256 and 1 <= result.flush_interval_ms <= 600000 and result.pending_count == 0 and result.total_pushed == 0 and result.total_flushed == 0`

### `batch_should_flush(b: WeirBatcher, now_ms: int) -> bool`
Returns `true` iff `b.pending_count > 0` and either `b.pending_count >= b.max_count` or
`now_ms - b.first_ts_ms >= b.flush_interval_ms`.
- Returns `(b.pending_count == 0 implies not result) and (b.pending_count >= b.max_count implies result)`

### `batch_push(b: WeirBatcher, key: bytes, payload_json: bytes, amount: int, now_ms: int) -> bool`
Appends one event (`amount` clamped to `0..=1000000`) to `b`, recording `first_ts_ms = now_ms`
when `b` was empty, preserving exact item and unit conservation, and returning
`batch_should_flush(b, now_ms)`.
- Returns `b.total_pushed == b.pending_count + b.total_flushed and b.total_units_in == b.pending_units + b.total_units_flushed and (b.pending_count >= b.max_count implies result) and (b.pending_count == 0 implies not result)`

### `batch_drain_json(b: WeirBatcher) -> bytes`
Drains all pending events from `b` into a compact RFC 8259 JSON array
`[{"key":"...","amount":N,"payload":...},...]`, transferring `pending_count` -> `total_flushed`
and `pending_units` -> `total_units_flushed` while preserving exact conservation. Returns `"[]"`
when empty.
- Returns `len(result) >= 2 and b.pending_count == 0 and b.pending_units == 0 and b.total_pushed == b.total_flushed and b.total_units_in == b.total_units_flushed`

### `batch_is_conserved(b: WeirBatcher) -> bool`
Returns `true` iff `b.total_pushed == b.pending_count + b.total_flushed` and
`b.total_units_in == b.pending_units + b.total_units_flushed`.
- Unchecked: `runtime conservation check guaranteed by WeirBatcher struct invariant; covered by weir_v1_2_suite`
