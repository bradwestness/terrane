# ext/cache/backplane

Transport-agnostic **FusionCache-Style Backplane** wire codec and Z3-verified self-origin
loop-suppression state machine (`Only: alloc`). Encodes and decodes compact RFC 8259 JSON
invalidation envelopes (`SET`, `REMOVE`, `EXPIRE`, `CLEAR_TAG`) portable across Redis Pub/Sub,
NATS, Kafka, or deterministic in-memory simulation buses.

## Constants
- `BP_OP_INVALID = 0`
- `BP_OP_SET = 1`
- `BP_OP_REMOVE = 2`
- `BP_OP_EXPIRE = 3`
- `BP_OP_CLEAR_TAG = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cache/l1` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Publish `bp_encode` messages over Redis Pub/Sub (`ext/cache/redis_l2`), NATS, or Kafka whenever a cache entry is mutated, and feed received messages to `bp_apply_to_l1` (which suppresses self-origin echoes and preserves Fail-Safe stale fallback on `BP_OP_SET`, `BP_OP_EXPIRE`, and `BP_OP_CLEAR_TAG`).

## Invariants
- `BackplaneMessage`: `0 <= op and op <= 4`

## Behavior

### `bp_encode(origin_id: bytes, op: int, key: bytes, tag: bytes, ts_ms: int) -> bytes`
Encodes a backplane notification envelope (`v=1`) as compact RFC 8259 JSON. Returns `""` if `op`
is outside `1..=4` or `origin_id` is empty.
- Returns `(op < 1 or op > 4 or len(origin_id) == 0) implies len(result) == 0`
- Unchecked: `JSON backplane encoder; covered by ext/cache unit tests`

### `bp_decode(raw: bytes) -> BackplaneMessage`
Decodes a JSON backplane envelope into a validated `BackplaneMessage`. Sets `result.ok == false`
on malformed JSON, unsupported version, missing origin, or out-of-range `op`.
- Returns `0 <= result.op <= 4 and (len(raw) < 2 implies not result.ok)`
- Unchecked: `JSON backplane decoder; covered by ext/cache unit tests`

### `bp_should_apply(local_origin_id: bytes, msg: BackplaneMessage) -> bool`
Z3-verified self-origin loop-suppression guard: returns `false` whenever `not msg.ok`, `msg.op`
is invalid, `local_origin_id` is empty, or `msg.origin_id` matches `local_origin_id`.
- Returns `(not msg.ok or msg.op < 1 or msg.op > 4 or len(local_origin_id) == 0) implies not result`
- Unchecked: `compares origin_id bytes to suppress self-echoes; covered by ext/cache unit tests`

### `bp_apply_to_l1(c: ext/cache/l1::L1Cache, local_origin_id: bytes, raw: bytes, now_ms: int) -> bool`
Decodes `raw`, suppresses self-origin echoes, and applies the peer invalidation to `c`
(`BP_OP_REMOVE` hard-removes; `BP_OP_SET`, `BP_OP_EXPIRE`, and `BP_OP_CLEAR_TAG` soft-expire to
preserve Fail-Safe stale fallback). Returns `true` iff a peer invalidation was applied.
- Returns `c.max_entries == old(c.max_entries) and (len(raw) < 2 implies not result)`
- Unchecked: `mutates L1Cache from peer backplane message; covered by ext/cache unit tests`
