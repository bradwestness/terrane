# ext/weir/dlq

Bounded, Z3-verified in-memory Dead-Letter Queue ring store (`WeirDlq`, `Only: alloc`) for
capturing, inspecting, and replaying shed or failed Weir events with monotonic IDs and zero
unbounded memory growth.

## Constants
- `DLQ_MAX_CAP = 512`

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

## Behavior

### `dlq_new(cap: int) -> WeirDlq`

Allocates a bounded `WeirDlq` ring buffer with capacity clamped to `1..=512`.

- Returns `result.cap >= 1 and result.cap <= 512 and result.count == 0 and result.total_captured == 0 and result.total_replayed == 0`

### `dlq_push(d: WeirDlq, signal_id: bytes, reason: bytes, key: bytes, amount: int, payload: bytes, headers_kv: bytes, ts_ms: int) -> int`

Appends a shed/failed event to `d`, evicting the oldest occupied slot when full, and returns its
assigned monotonic ID (`>= 1`).

- Returns `result >= 1`
- Unchecked: `mutates bounded DLQ ring arrays and arena; covered by weir unit tests`

### `dlq_len(d: WeirDlq) -> int`

Returns the current number of active un-replayed items stored in `d` (`0 <= result <= d.cap`).

- Returns `(d.count >= 0 implies result == d.count) and (d.count < 0 implies result == 0)`

### `dlq_total_captured(d: WeirDlq) -> int`

Returns the cumulative count of events captured into `d` since creation.

- Returns `(d.total_captured >= 0 implies result == d.total_captured) and (d.total_captured < 0 implies result == 0)`

### `dlq_total_replayed(d: WeirDlq) -> int`

Returns the cumulative count of events extracted for replay from `d`.

- Returns `(d.total_replayed >= 0 implies result == d.total_replayed) and (d.total_replayed < 0 implies result == 0)`

### `dlq_list_json(d: WeirDlq, limit: int) -> bytes`

Serializes active items in `d` (up to `clamp(limit, 1, 512)`) as RFC 8259 JSON
`{"count":N,"total_captured":C,"total_replayed":R,"items":[...]}`.

- Returns `len(result) >= 2`
- Unchecked: `JSON ring serializer; covered by ext/weir unit tests`

### `dlq_take_by_id(d: WeirDlq, id: int) -> DlqItem`

Removes and returns the active item with matching `id` (`result.id == id`), incrementing
`total_replayed`, or returns an empty `DlqItem` (`result.id == 0`) if absent.

- Returns `result.id >= 0 and (id <= 0 implies result.id == 0)`
- Unchecked: `mutates bounded DLQ ring arrays; covered by ext/weir unit tests`

### `dlq_pop_oldest(d: WeirDlq) -> DlqItem`

Removes and returns the oldest active item in `d` (`result.id >= 1`), incrementing
`total_replayed`, or returns an empty `DlqItem` (`result.id == 0`) when empty.

- Returns `result.id >= 0`
- Unchecked: `mutates bounded DLQ ring arrays; covered by ext/weir unit tests`
