# ext/weir/conn_stratadb

Thin, opt-in **StrataDB** Connect / HTTP-JSON connector adapter (`ext/weir/conn_stratadb`) wiring
StrataDB's commit-log Change Feed (`EnsureConsumer` -> `Subscribe` -> `Checkpoint`) and document
write API (`Put` with automatic RFC 9562 UUIDv7 write idempotency) directly into `ext/weir/host`
as pluggable fault-isolated `SourcePollFn` subscribers and `SinkWriteFn` writers.

Compatible with both production StrataDB clusters and the in-memory StrataDB Testcontainers
emulator (`ext/testcontainers/presets::tc_stratadb_emulator_spec`).

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/crypto` (allow: `alloc, rng`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/weir/envelope` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Create a `StrataDbConnConfig` with `stratadb_config_new(base_url, namespace, keyspace, consumer_group)`, optionally attach a bearer JWT via `stratadb_config_with_bearer` or tuple-key prefix via `stratadb_config_with_prefix`, and pass `stratadb_source_poll(weir_host_ingestor(h), cfg, signal_id)` to `weir_host_spawn_source` and `stratadb_sink_write(cfg)` inside your `WeirHost` sink dispatcher.

## Behavior

### `stratadb_config_new(base_url: bytes, namespace: bytes, keyspace: bytes, consumer_group: bytes) -> StrataDbConnConfig`
Constructs a `StrataDbConnConfig` targeting StrataDB's Connect / HTTP-JSON endpoint `base_url`
(trimming trailing `/`), defaulting empty `namespace`/`keyspace` to `"default"` and empty
`consumer_group` to `"weir"`, with `from_beginning = true`, `max_items = 32`, `wait_ms = 200`,
and `timeout_ms = 5000`.
- Returns `result.max_items == 32 and result.wait_ms == 200 and result.timeout_ms == 5000`

### `stratadb_config_with_bearer(cfg: StrataDbConnConfig, token: bytes) -> StrataDbConnConfig`
Returns a copy of `cfg` sending `Authorization: Bearer <token>` on every StrataDB RPC.
- Returns `len(result.bearer_token) == len(token)`

### `stratadb_config_with_prefix(cfg: StrataDbConnConfig, key_prefix: bytes) -> StrataDbConnConfig`
Returns a copy of `cfg` prepending `key_prefix` as the first tuple component when writing string
sink keys (ignored when `RouteResult.out_key` is already a JSON tuple array such as `["a","b"]`).
- Returns `len(result.key_prefix) == len(key_prefix)`

### `stratadb_config_with_poll(cfg: StrataDbConnConfig, from_beginning: bool, max_items: int, wait_ms: int, timeout_ms: int) -> StrataDbConnConfig`
Returns a copy of `cfg` with poll parameters clamped to valid StrataDB bounds (`max_items` in
`1..=1024`, `wait_ms` in `10..=5000`, `timeout_ms` in `100..=60000`).
- Returns `1 <= result.max_items <= 1024 and 10 <= result.wait_ms <= 5000 and 100 <= result.timeout_ms <= 60000`

### `stratadb_build_ensure_consumer_body(cfg: StrataDbConnConfig) -> bytes`
Builds the RFC 8259 JSON request body for `POST /strata.v1.StrataAdmin/EnsureConsumer`.
- Returns `len(result) >= 2`

### `stratadb_build_subscribe_body(cfg: StrataDbConnConfig, use_checkpoint: bool) -> bytes`
Builds the RFC 8259 JSON request body for `POST /strata.v1.StrataFeed/Subscribe` using
`from_checkpoint: true` when `use_checkpoint` is true, otherwise `from_beginning` or `from_latest`.
- Returns `len(result) >= 2`

### `stratadb_build_checkpoint_body(cfg: StrataDbConnConfig, safe_cursors_raw: bytes) -> bytes`
Builds the RFC 8259 JSON request body for `POST /strata.v1.StrataFeed/Checkpoint` wrapping
`safe_cursors_raw` (falling back to `"[]"` if empty or invalid JSON).
- Returns `len(result) >= 2`

### `stratadb_build_put_body(cfg: StrataDbConnConfig, out_key: bytes, out_payload: bytes, idem_key: bytes) -> bytes`
Builds the RFC 8259 JSON request body for `POST /strata.v1.StrataData/Put`. If `out_key` is a
valid JSON array it is emitted directly as `"key"`; otherwise `"key"` is encoded as `[key_prefix,
out_key]` (or `[out_key]` when `key_prefix` is empty). Valid JSON `out_payload` is emitted
directly under `"json"`, while raw non-JSON bytes are wrapped as `{"raw":"..."}`.
- Returns `len(result) >= 2`

### `stratadb_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: StrataDbConnConfig, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a resilient, `arena_scope`-safe StrataDB Change Feed consumer closure for
`weir_host_spawn_source`. Ensures the consumer group via `/strata.v1.StrataAdmin/EnsureConsumer`,
polls `/strata.v1.StrataFeed/Subscribe`, normalizes every `"type": "change"` event (`upsert` /
`delete`) into `SignalEnvelope` (`SRC_STRATADB`), submits each to `ingest(ev)`, and commits
`safe_cursors` via `/strata.v1.StrataFeed/Checkpoint` only when every item routes cleanly. Returns
the delivered item count (`>= 0`) or `STEP_TRANSIENT` (`-1`) on transport/server failure.
- Unchecked: `constructs live StrataDB HTTP-JSON change-feed SourcePollFn closure; covered by E2E loopback tests`

### `stratadb_sink_write(cfg: StrataDbConnConfig) -> ext/weir/envelope::SinkWriteFn`
Creates an idempotent StrataDB document writer closure for `WeirHost` sink dispatch that POSTs
`RouteResult` to `/strata.v1.StrataData/Put` with a fresh RFC 9562 UUIDv7 `idempotency_key` so
`WeirHost` retries never duplicate writes. Returns `0` on `200 OK` or `-1` on transport/server
failure so `WeirHost`'s per-sink circuit breaker and DLQ shedding handle downstream outages.
- Unchecked: `constructs live StrataDB HTTP-JSON document SinkWriteFn closure; covered by E2E loopback tests`
