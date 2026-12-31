# ext/weir/testing

Zero-socket, zero-thread, deterministic in-memory **Weir Test Harness** (`Only: alloc`) for unit
testing `WeirGraph` topologies, valve routing, bounded stock backpressure, inbound TTL
deduplication, simulated downstream sink outages (`weir_test_trip_sink` / `weir_test_recover_sink`),
virtual clock advancement (`weir_test_advance_ms`), DLQ capture & replay, and exact mass
conservation inside `terrane test`.

## Constants
- `TEST_MAX_SINKS = 64`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)
- `ext/weir/envelope` (allow: `alloc`)
- `ext/weir/dlq` (allow: `alloc`)
- `ext/weir/dedup` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `weir_test_new(graph, 64)` inside `Only: alloc` Plate unit tests to inject `SignalEnvelope` + `RouteResult` pairs, trip/recover downstream sinks, advance virtual time, replay captured DLQ entries, and assert routing counts, DLQ depth, sink deliveries, and global conservation without opening a single TCP socket or sleeping.

## Behavior

### `weir_test_new(g: ext/weir/graph::WeirGraph, dlq_cap: int) -> WeirTestHarness`
Creates a deterministic in-memory `WeirTestHarness` backed by `WeirEngine`, `WeirDlq`, and
`WeirDedup` with virtual clock initialized to `1000` ms.
- Returns `result.now_ms == 1000 and result.total_injected == 0 and result.total_delivered == 0 and result.total_shed == 0`

### `weir_test_enable_dedup(h: WeirTestHarness, ttl_ms: int) -> unit`
Enables (or disables when `ttl_ms <= 0`) inbound key deduplication against `h`'s virtual clock.
- Returns `h.dedup_enabled == (ttl_ms > 0)`

### `weir_test_advance_ms(h: WeirTestHarness, delta_ms: int) -> int`
Advances `h`'s deterministic virtual clock by `clamp(delta_ms, 0, 86400000)` milliseconds and
returns the new `now_ms`.
- Returns `result >= old(h.now_ms)`

### `weir_test_trip_sink(h: WeirTestHarness, sink_slot: int) -> unit`
Marks simulated sink slot `sink_slot` (`0..63`) tripped so subsequent deliveries to that sink shed
to DLQ automatically.
- Unchecked: `mutates sink_tripped buffer slot; covered by weir_v1_2_suite`

### `weir_test_recover_sink(h: WeirTestHarness, sink_slot: int) -> unit`
Clears the tripped state on simulated sink slot `sink_slot` (`0..63`) so subsequent deliveries and
DLQ replays succeed.
- Unchecked: `mutates sink_tripped buffer slot; covered by weir_v1_2_suite`

### `weir_test_inject(h: WeirTestHarness, ev: ext/weir/envelope::SignalEnvelope, r: ext/weir/envelope::RouteResult, sink_slot: int) -> int`
Injects `ev` with routing decision `r` targeting `sink_slot` (`0..63`) into `h`, enforcing
optional TTL dedup at `h.now_ms`, bounded stock & damping-gate conservation, tripped-sink DLQ
shedding, and per-node / per-sink accounting. Returns the routed node index (`>= 0`) or `-1` on
invalid topology/node IDs.
- Returns `result >= -1`
- Unchecked: `mutates WeirEngine, WeirDlq, WeirDedup, and harness counters; covered by weir_v1_2_suite`

### `weir_test_replay_dlq_all(h: WeirTestHarness, valve_node: bytes, dest_node: bytes, dlq_node: bytes, sink_slot: int) -> int`
Drains all currently captured DLQ items in `h` (up to `h.dlq.cap`) and re-injects each one
bypassing inbound dedup, returning the count replayed (`>= 0`).
- Returns `result >= 0`
- Unchecked: `drains WeirDlq and re-injects into WeirTestHarness; covered by weir_v1_2_suite`

### `weir_test_assert_routed(h: WeirTestHarness, node_id: bytes, expected: int) -> bool`
Returns `true` iff topology node `node_id` exists in `h` and has received exactly `expected`
routed events.
- Unchecked: `compares node_routed slot against expected; covered by weir_v1_2_suite`

### `weir_test_assert_dlq_count(h: WeirTestHarness, expected: int) -> bool`
Returns `true` iff `dlq_len(h.dlq) == expected`.
- Returns `result == (h.dlq.count == expected)`

### `weir_test_assert_sink_delivered(h: WeirTestHarness, sink_slot: int, expected: int) -> bool`
Returns `true` iff `0 <= sink_slot < 64` and `sink_delivered[sink_slot] == expected`.
- Unchecked: `compares sink_delivered slot against expected; covered by weir_v1_2_suite`

### `weir_test_assert_conserved(h: WeirTestHarness) -> bool`
Returns `true` iff the underlying `WeirEngine` satisfies exact mass conservation.
- Unchecked: `delegates to ext/weir/runtime::engine_is_conserved`
