# ext/pave/pubsub_backplane

Transport-agnostic cross-pod **Pave PubSub Backplane** wire codec and Z3-verified self-origin
loop-suppression guard (`Only: alloc`).

Encodes and decodes compact RFC 8259 JSON envelopes for live SSE (`PS_BP_SSE = 0`) and WebSocket
(`PS_BP_WS = 1`) broadcasts portable across **any** messaging or database transport — PostgreSQL
`LISTEN`/`NOTIFY`, NATS (`ext/nats`), Kafka (`ext/kafka`), AMQP (`ext/amqp`), Redis/Valkey
(`ext/redis`), or deterministic in-memory test buses — with zero vendor lock-in.

## Constants
- `PS_BP_SSE = 0`
- `PS_BP_WS = 1`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Never hard-code a single backplane broker inside Pave controllers: encode cross-pod broadcasts with `ps_bp_encode_sse` / `ps_bp_encode_ws`, ship the JSON bytes over whichever transport your deployment already runs (Postgres `LISTEN`/`NOTIFY`, NATS, Kafka, AMQP, or Redis/Valkey), and feed received messages into `ext/pave/pubsub::pubsub_apply_backplane` (which automatically suppresses self-origin echoes).

## Invariants
- `PubSubBackplaneMsg`: `0 <= kind and kind <= 1`

## Behavior

### `ps_bp_encode_sse(origin_id: bytes, topic: bytes, event_name: bytes, data: bytes, event_id: bytes) -> bytes`
Encodes a cross-pod SSE broadcast envelope (`v=1`, `k=0`) as compact RFC 8259 JSON. Returns `""`
if `origin_id` or `topic` is empty or `topic` exceeds 64 bytes.
- Returns `(len(origin_id) == 0 or len(topic) == 0 or len(topic) > 64) implies len(result) == 0`
- Unchecked: `RFC 8259 JSON SSE backplane encoder; covered by pubsub_backplane_suite`

### `ps_bp_encode_ws(origin_id: bytes, topic: bytes, msg: bytes) -> bytes`
Encodes a cross-pod WebSocket text broadcast envelope (`v=1`, `k=1`) as compact RFC 8259 JSON.
Returns `""` if `origin_id` or `topic` is empty or `topic` exceeds 64 bytes.
- Returns `(len(origin_id) == 0 or len(topic) == 0 or len(topic) > 64) implies len(result) == 0`
- Unchecked: `RFC 8259 JSON WS backplane encoder; covered by pubsub_backplane_suite`

### `ps_bp_decode(raw: bytes) -> PubSubBackplaneMsg`
Decodes a JSON backplane envelope into a validated `PubSubBackplaneMsg`. Sets `result.ok == false`
on malformed JSON, unsupported version (`v != 1`), invalid kind, missing `origin`/`topic`, or
`len(topic) > 64`.
- Returns `0 <= result.kind <= 1 and (len(raw) < 2 implies not result.ok)`
- Unchecked: `RFC 8259 JSON PubSub backplane decoder; covered by pubsub_backplane_suite`

### `ps_bp_should_apply(local_origin_id: bytes, msg: PubSubBackplaneMsg) -> bool`
Z3-verified self-origin loop-suppression guard: returns `false` whenever `not msg.ok`,
`local_origin_id` is empty, or `msg.origin_id` matches `local_origin_id`.
- Returns `(not msg.ok or len(local_origin_id) == 0) implies not result`
- Unchecked: `compares origin_id bytes to suppress self-echoes; covered by pubsub_backplane_suite`
