# ext/weir/envelope

Pure (`Only: alloc`), Z3-verified unified connector **Signal Envelope**, **Route Result**,
**Worker Resilience Policy**, and exhaustively verified Mermaid `stateDiagram-v2` **Worker
Resilience FSM** shared across all heterogeneous Weir sources (Kafka, AMQP, NATS, webhooks,
cron/interval pollers, durable `ext/jobs` queues, and HTTP API ingestion) and sinks.

## Constants
- `SRC_KAFKA = 0`
- `SRC_AMQP = 1`
- `SRC_NATS = 2`
- `SRC_WEBHOOK = 3`
- `SRC_CRON = 4`
- `SRC_JOBS = 5`
- `SRC_HTTP_API = 6`
- `SRC_CUSTOM = 7`
- `SRC_SERVICEBUS = 8`
- `SRC_STRATADB = 9`
- `SINK_KAFKA = 0`
- `SINK_AMQP = 1`
- `SINK_NATS = 2`
- `SINK_WEBHOOK = 3`
- `SINK_SQL = 4`
- `SINK_JOBS = 5`
- `SINK_DLQ = 6`
- `SINK_CUSTOM = 7`
- `SINK_SERVICEBUS = 8`
- `SINK_STRATADB = 9`
- `WORKER_STARTING = 0`
- `WORKER_HEALTHY = 1`
- `WORKER_BACKOFF = 2`
- `WORKER_CIRCUIT_OPEN = 3`
- `WORKER_FATAL = 4`
- `WORKER_STOPPED = 5`
- `EV_READY = 0`
- `EV_TRANSIENT_ERR = 1`
- `EV_BREAKER_TRIP = 2`
- `EV_HALF_OPEN_PROBE = 3`
- `EV_FATAL_ERR = 4`
- `EV_STOP = 5`
- `STEP_OK = 0`
- `STEP_TRANSIENT = -1`
- `STEP_FATAL = -2`
- `CRIT_DEGRADABLE = 0`
- `CRIT_CRITICAL = 1`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Normalize every inbound source (Kafka, AMQP, NATS, webhook, cron, `ext/jobs`, or HTTP API) into `SignalEnvelope` via `envelope_new`, evaluate your `ext/rules` / `ext/cel` valve router to emit a `RouteResult`, and configure per-worker / per-sink resilience policies via `worker_policy_default` or `worker_policy_new`.

## Invariants
- `WorkerPolicy`: `1 <= base_backoff_ms <= 60000 and base_backoff_ms <= max_backoff_ms <= 300000 and 1 <= breaker_threshold <= 1000 and 10 <= breaker_cooldown_ms <= 3600000 and 0 <= idle_poll_ms <= 60000 and 0 <= max_sink_retries <= 8 and 0 <= criticality <= 1`

## State Machine

```mermaid
stateDiagram-v2
  [*] --> Starting
  Starting --> Healthy : ready
  Starting --> Backoff : transient_err
  Starting --> CircuitOpen : breaker_trip
  Starting --> Fatal : fatal_err
  Starting --> Stopped : stop
  Healthy --> Healthy : ready
  Healthy --> Backoff : transient_err
  Healthy --> CircuitOpen : breaker_trip
  Healthy --> Fatal : fatal_err
  Healthy --> Stopped : stop
  Backoff --> Healthy : ready
  Backoff --> Backoff : transient_err
  Backoff --> CircuitOpen : breaker_trip
  Backoff --> Fatal : fatal_err
  Backoff --> Stopped : stop
  CircuitOpen --> Backoff : half_open_probe
  CircuitOpen --> Healthy : ready
  CircuitOpen --> CircuitOpen : breaker_trip
  CircuitOpen --> Fatal : fatal_err
  CircuitOpen --> Stopped : stop
  Fatal --> Fatal : fatal_err
  Fatal --> Stopped : stop
  Stopped --> Stopped : stop
```

## Behavior

### `source_kind_name(kind: int) -> bytes`
Maps a `SRC_*` constant (`0..=9`) to its canonical lowercase label (`"kafka"`, `"amqp"`,
`"nats"`, `"webhook"`, `"cron"`, `"jobs"`, `"http_api"`, `"custom"`, `"servicebus"`, `"stratadb"`).
- Returns `len(result) >= 4`

| kind | returns |
| --- | --- |
| 0 | "kafka" |
| 1 | "amqp" |
| 2 | "nats" |
| 3 | "webhook" |
| 4 | "cron" |
| 5 | "jobs" |
| 6 | "http_api" |
| 7 | "custom" |
| 8 | "servicebus" |
| 9 | "stratadb" |
| 99 | "custom" |

### `sink_kind_name(kind: int) -> bytes`
Maps a `SINK_*` constant (`0..=9`) to its canonical lowercase label (`"kafka"`, `"amqp"`,
`"nats"`, `"webhook"`, `"sql"`, `"jobs"`, `"dlq"`, `"custom"`, `"servicebus"`, `"stratadb"`).
- Returns `len(result) >= 3`

| kind | returns |
| --- | --- |
| 0 | "kafka" |
| 1 | "amqp" |
| 2 | "nats" |
| 3 | "webhook" |
| 4 | "sql" |
| 5 | "jobs" |
| 6 | "dlq" |
| 7 | "custom" |
| 8 | "servicebus" |
| 9 | "stratadb" |
| 99 | "custom" |

### `worker_state_name(state: int) -> bytes`
Maps a `WORKER_*` constant (`0..=5`) to its canonical lowercase status name.
- Returns `len(result) >= 5`

| state | returns |
| --- | --- |
| 0 | "starting" |
| 1 | "healthy" |
| 2 | "backoff" |
| 3 | "circuit_open" |
| 4 | "fatal" |
| 5 | "stopped" |
| 99 | "stopped" |

### `worker_state_is_terminal(state: int) -> bool`
Returns `true` iff `state` is `WORKER_FATAL` (`4`) or `WORKER_STOPPED` (`5`).
- Returns `result == (state == 4 or state == 5)`

| state | returns |
| --- | --- |
| 0 | false |
| 1 | false |
| 2 | false |
| 3 | false |
| 4 | true |
| 5 | true |

### `worker_fsm_step(state: int, event: int) -> int`
Applies resilience lifecycle event (`EV_READY=0`, `EV_TRANSIENT_ERR=1`, `EV_BREAKER_TRIP=2`,
`EV_HALF_OPEN_PROBE=3`, `EV_FATAL_ERR=4`, `EV_STOP=5`) to `state` (`0..=5`), returning the next
valid state (`0..=5`). Terminal states never return to active states (`STOPPED` stays `STOPPED`;
`FATAL` transitions only to `STOPPED` on `EV_STOP`).
- Given `0 <= state <= 5 and 0 <= event <= 5`
- Returns `0 <= result <= 5 and (state == 5 implies result == 5) and (state == 4 implies (result == 4 or result == 5)) and (event == 5 implies result == 5)`

| state | event | returns |
| --- | --- | --- |
| 0 | 0 | 1 |
| 0 | 1 | 2 |
| 1 | 1 | 2 |
| 2 | 2 | 3 |
| 3 | 3 | 2 |
| 3 | 0 | 1 |
| 2 | 4 | 4 |
| 3 | 5 | 5 |
| 4 | 0 | 4 |
| 4 | 5 | 5 |
| 5 | 0 | 5 |

### `worker_policy_default() -> WorkerPolicy`
Returns production resilience defaults (`base_backoff_ms=100`, `max_backoff_ms=15000`,
`breaker_threshold=5`, `breaker_cooldown_ms=5000`, `idle_poll_ms=50`, `max_sink_retries=2`,
`criticality=CRIT_DEGRADABLE`).
- Returns `result.base_backoff_ms == 100 and result.max_backoff_ms == 15000 and result.breaker_threshold == 5 and result.breaker_cooldown_ms == 5000 and result.idle_poll_ms == 50 and result.max_sink_retries == 2 and result.criticality == 0`

### `worker_policy_new(base_backoff_ms: int, max_backoff_ms: int, breaker_threshold: int, breaker_cooldown_ms: int, idle_poll_ms: int, max_sink_retries: int, criticality: int) -> WorkerPolicy`
Constructs a bounded `WorkerPolicy` with all parameters clamped into their Z3-proved invariant
ranges (`base_backoff_ms` in `1..=60000`, `max_backoff_ms` in `base_backoff_ms..=300000`,
`breaker_threshold` in `1..=1000`, `breaker_cooldown_ms` in `10..=3600000`, `idle_poll_ms` in
`0..=60000`, `max_sink_retries` in `0..=8`, `criticality` in `0..=1`).
- Returns `1 <= result.base_backoff_ms <= 60000 and result.base_backoff_ms <= result.max_backoff_ms <= 300000 and 1 <= result.breaker_threshold <= 1000 and 10 <= result.breaker_cooldown_ms <= 3600000 and 0 <= result.idle_poll_ms <= 60000 and 0 <= result.max_sink_retries <= 8 and 0 <= result.criticality <= 1`

### `worker_policy_with_criticality(p: WorkerPolicy, criticality: int) -> WorkerPolicy`
Returns a copy of `p` with `criticality` set to `CRIT_CRITICAL` (`1`) when `criticality != 0`,
else `CRIT_DEGRADABLE` (`0`).
- Returns `(criticality != 0 implies result.criticality == 1) and (criticality == 0 implies result.criticality == 0) and result.base_backoff_ms == p.base_backoff_ms and result.max_backoff_ms == p.max_backoff_ms`

### `envelope_new(signal_id: bytes, source_kind: int, channel: bytes, key: bytes, traceparent: bytes, amount: int, headers_kv: bytes, payload_json: bytes, received_at_ms: int) -> SignalEnvelope`
Creates a normalized `SignalEnvelope` with `source_kind` clamped to `0..=9` and `amount` clamped
to `0..=1000000000`.
- Returns `0 <= result.source_kind <= 9 and 0 <= result.amount <= 1000000000`

### `route_result_new(valve_node: bytes, dest_node: bytes, dlq_node: bytes, sink_id: bytes, out_key: bytes, out_payload: bytes, out_headers_kv: bytes, amount: int) -> RouteResult`
Creates a normal (non-DLQ) `RouteResult` produced by a Valve / rules-engine router with `amount`
clamped to `0..=1000000000` and `to_dlq == false`.
- Returns `not result.to_dlq and 0 <= result.amount <= 1000000000`

### `route_result_dlq(valve_node: bytes, dlq_node: bytes, sink_id: bytes, out_key: bytes, out_payload: bytes, out_headers_kv: bytes, amount: int) -> RouteResult`
Creates a DLQ-bound `RouteResult` with `to_dlq == true` and `dest_node == dlq_node`.
- Returns `result.to_dlq and 0 <= result.amount <= 1000000000`

### `envelope_to_json(ev: SignalEnvelope) -> bytes`
Serializes `ev` as compact RFC 8259 JSON for logging, auditing, or outbound webhook/DLQ payloads.
- Returns `len(result) >= 2`
- Unchecked: `RFC 8259 JSON formatter; covered by ext/weir unit tests`
