# ext/kafka/client

Pure-Terrane, Z3-verified Apache Kafka broker client over dual-stack TCP (`std/net/tcp`) and
pure-Terrane TLS 1.3 (`ext/tls`). Supports SASL `PLAIN`, `SCRAM-SHA-256`, `SCRAM-SHA-512`, and
`OAUTHBEARER` authentication, Tier 1 `ApiVersions` / `Metadata` / `ListOffsets` / `Produce` /
`Fetch` (with RecordBatch v2 CRC32C verification and `none` / `gzip` / `zstd` compression),
and Tier 2 `poll()`-driven consumer groups supporting both classic
`FindCoordinator` / `JoinGroup` / `SyncGroup` / `Heartbeat` / `LeaveGroup` and KIP-848
`ConsumerGroupHeartbeat` plus `OffsetFetch` / `OffsetCommit`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Guidance
- Single-broker Kafka wire client. For multi-broker clusters (including Confluent Cloud and Redpanda), prefer `ext/kafka/cluster` (`kafka_cluster_connect`, `kafka_cluster_produce_one`, `kafka_cluster_consumer_*`) which handles partition-leader and coordinator routing automatically; use `codec=4` (zstd) for compact batches.

## Behavior

### `kafka_config_default(host: bytes, port: int) -> KafkaConfig`
Creates a cleartext TCP `KafkaConfig` targeting `(host, port)` with `client_id = "terrane-kafka"`,
`sasl_mech = SASL_NONE`, and `timeout_ms = 5000`.
- Returns `result.port == port and not result.use_tls and result.sasl_mech == 0`

### `kafka_config_tls(host: bytes, port: int, tls_cfg: ext/tls/conn::TlsConfig) -> KafkaConfig`
Creates a TLS 1.3 `KafkaConfig` targeting `(host, port)` using `tls_cfg`.
- Returns `result.port == port and result.use_tls and result.sasl_mech == 0`

### `kafka_config_with_sasl_plain(cfg: KafkaConfig, username: bytes, password: bytes) -> KafkaConfig`
Returns a copy of `cfg` configured for SASL `PLAIN` authentication.
- Returns `result.sasl_mech == 1`

### `kafka_config_with_scram_sha256(cfg: KafkaConfig, username: bytes, password: bytes) -> KafkaConfig`
Returns a copy of `cfg` configured for SASL `SCRAM-SHA-256` authentication.
- Returns `result.sasl_mech == 2`

### `kafka_config_with_scram_sha512(cfg: KafkaConfig, username: bytes, password: bytes) -> KafkaConfig`
Returns a copy of `cfg` configured for SASL `SCRAM-SHA-512` authentication.
- Returns `result.sasl_mech == 3`

### `kafka_config_with_oauthbearer(cfg: KafkaConfig, token: bytes, authzid: bytes) -> KafkaConfig`
Returns a copy of `cfg` configured for SASL `OAUTHBEARER` authentication.
- Returns `result.sasl_mech == 4`

### `kafka_config_with_endpoint(cfg: KafkaConfig, host: bytes, port: int) -> KafkaConfig`
Returns a copy of `cfg` targeting broker `(host, port)` while preserving TLS, SASL, client ID,
and timeout settings.
- Returns `result.port == port and result.use_tls == cfg.use_tls and result.sasl_mech == cfg.sasl_mech`

### `kafka_connect(cfg: KafkaConfig) -> KafkaConn`
Connects over TCP or TLS 1.3 to `(cfg.host, cfg.port)`, negotiates `ApiVersions` v0, and runs
`SaslHandshake` v1 + `SaslAuthenticate` v1 when `cfg.sasl_mech != SASL_NONE`. Fails closed on
invalid ports, handshake errors, or SCRAM server-signature mismatch.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `kafka_is_open(conn: KafkaConn) -> bool`
Returns `true` iff `conn` is open and healthy.
- Returns `result == conn.ok`

### `kafka_last_error(conn: KafkaConn) -> bytes`
Returns the last transport or protocol error recorded on `conn` (or `""` if none).
- Unchecked: `trivial field accessor on KafkaConn; covered by E2E Suite #89`

### `kafka_close(conn: KafkaConn) -> unit`
Closes `conn` (sending TLS `close_notify` when encrypted) and marks it closed.
- Unchecked: `performs live TCP/TLS socket teardown; covered by E2E Suite #89`

### `kafka_rpc(conn: KafkaConn, req_frame: bytes, expected_corr_id: int) -> bytes`
Writes a length-prefixed Kafka request frame, reads the 4-byte length prefix and exact response
body (`4..=16777216` bytes), and verifies that the response correlation ID matches
`expected_corr_id`. Returns `""` on error.
- When `not conn.ok`, returns `len(result) == 0`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_api_versions_max(conn: KafkaConn, api_key: int) -> int`
Queries `ApiVersions` v0 and returns the broker's maximum supported version for `api_key`, or
`-1` on error.
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_metadata(conn: KafkaConn, topic: bytes) -> ext/kafka/wire::KafkaMetaResp`
Queries `Metadata` v1 for `topic` (or all topics when `topic` is empty).
- When `not conn.ok`, returns `not result.ok`

### `kafka_partition_leader(conn: KafkaConn, topic: bytes, partition: int) -> ext/kafka/wire::KafkaCoordResp`
Queries `Metadata` v1 for `topic` and resolves the leader broker `(node_id, host, port)` for
`partition`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_list_offsets(conn: KafkaConn, topic: bytes, partition: int, timestamp: int) -> ext/kafka/wire::KafkaOffsetResp`
Queries `ListOffsets` v2 for `(topic, partition)` at `timestamp` (`OFFSET_EARLIEST = -2`,
`OFFSET_LATEST = -1`).
- When `not conn.ok`, returns `not result.ok`

### `kafka_produce_batch(conn: KafkaConn, topic: bytes, partition: int, acks: int, timeout_ms: int, batch_bytes: bytes) -> ext/kafka/wire::KafkaProduceResp`
Sends a pre-encoded RecordBatch v2 payload via `Produce` v3.
- When `not conn.ok`, returns `not result.ok`

### `kafka_produce_one(conn: KafkaConn, topic: bytes, partition: int, key: bytes, val: bytes, codec: int) -> ext/kafka/wire::KafkaProduceResp`
Encodes a single `(key, val)` record into a RecordBatch v2 frame using `codec` (`CODEC_NONE`,
`CODEC_GZIP`, or `CODEC_ZSTD`) and produces it with `acks = 1`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_fetch(conn: KafkaConn, topic: bytes, partition: int, fetch_offset: int, max_bytes: int, max_wait_ms: int) -> KafkaFetchResult`
Executes `Fetch` v4 for `(topic, partition)` at `fetch_offset`, verifies CRC32C and decompresses
any returned RecordBatch v2 payload (`none`/`gzip`/`zstd`) into a `KRB1` buffer inspectable with
`ext/kafka/batch::batch_record_*`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_find_coordinator(conn: KafkaConn, group_id: bytes) -> ext/kafka/wire::KafkaCoordResp`
Queries `FindCoordinator` v1 for consumer group `group_id`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_offset_fetch(conn: KafkaConn, group_id: bytes, topic: bytes, partition: int) -> ext/kafka/wire::KafkaOffsetResp`
Queries `OffsetFetch` v3 for committed offset of `(group_id, topic, partition)`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_offset_commit(conn: KafkaConn, group_id: bytes, generation_id: int, member_id: bytes, topic: bytes, partition: int, offset: int) -> int`
Commits `offset` for `(group_id, topic, partition)` via `OffsetCommit` v3, returning the broker
error code (`0` on success, `-1` on transport error).
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_consumer_new(group_id: bytes, topic: bytes, partition: int, use_kip848: bool) -> KafkaConsumer`
Constructs a `KafkaConsumer` configured for classic `JoinGroup`/`SyncGroup` (`use_kip848 = false`)
or KIP-848 `ConsumerGroupHeartbeat` (`use_kip848 = true`).
- Returns `not result.joined and result.use_kip848 == use_kip848`

### `kafka_consumer_join(conn: KafkaConn, consumer: KafkaConsumer) -> bool`
Joins the consumer group (via KIP-848 `ConsumerGroupHeartbeat` or classic
`FindCoordinator` -> `JoinGroup` -> `SyncGroup`) and resolves `consumer.next_offset` via
`OffsetFetch` with `ListOffsets(OFFSET_EARLIEST)` fallback.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_consumer_join_on_coord(conn: KafkaConn, consumer: KafkaConsumer) -> bool`
Runs classic `JoinGroup` -> `SyncGroup` (or KIP-848 `ConsumerGroupHeartbeat`) directly against
the routed group coordinator connection `conn` without issuing `FindCoordinator` or
`ListOffsets`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live coordinator RPC over net effect; covered by multi-broker E2E suite`

### `kafka_consumer_heartbeat(conn: KafkaConn, consumer: KafkaConsumer) -> bool`
Sends a single classic `Heartbeat` v1 (or KIP-848 `ConsumerGroupHeartbeat`) request on the
routed group coordinator connection `conn`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live coordinator heartbeat RPC over net effect; covered by multi-broker E2E suite`

### `kafka_consumer_poll(conn: KafkaConn, consumer: KafkaConsumer, max_bytes: int, max_wait_ms: int) -> KafkaFetchResult`
Sends a consumer-group heartbeat, fetches records from `consumer.next_offset`, verifies CRC32C
and decompresses into `KRB1`, and advances `consumer.next_offset` past received records.
- When `not conn.ok`, returns `not result.ok`

### `kafka_consumer_commit(conn: KafkaConn, consumer: KafkaConsumer) -> bool`
Commits `consumer.next_offset` via `OffsetCommit` v3.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_consumer_leave(conn: KafkaConn, consumer: KafkaConsumer) -> bool`
Gracefully leaves the consumer group (KIP-848 `member_epoch = -1` or classic `LeaveGroup` v1)
and clears `consumer.joined`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS Kafka broker RPC over net effect; covered by E2E Suite #89`

### `kafka_find_txn_coordinator(conn: KafkaConn, transactional_id: bytes) -> ext/kafka/wire::KafkaCoordResp`
Queries `FindCoordinator` v1 with `key_type = COORD_TXN` (`1`) for `transactional_id`.
- When `not conn.ok`, returns `not result.ok`

### `kafka_init_producer_id(conn: KafkaConn, transactional_id: bytes, txn_timeout_ms: int) -> KafkaProducerState`
Requests an idempotent or transactional `(producer_id, producer_epoch)` from the broker via
`InitProducerId` v0 (pass `""` for idempotent-only or a non-empty `transactional_id` for
transactional writes).
- When `not conn.ok`, returns `not result.ok`

### `kafka_begin_txn(st: KafkaProducerState) -> bool`
Marks an initialized transactional `KafkaProducerState` as in an active transaction.
- When `not st.ok`, returns `not result`
- Unchecked: `state-machine guard on KafkaProducerState; covered by live container & E2E suites`

### `kafka_add_partition_to_txn(conn: KafkaConn, st: KafkaProducerState, topic: bytes, partition: int) -> bool`
Registers `(topic, partition)` in the active transaction via `AddPartitionsToTxn` v0.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live transactional coordinator RPC; covered by live container & E2E suites`

### `kafka_produce_tx_one(conn: KafkaConn, st: KafkaProducerState, topic: bytes, partition: int, key: bytes, val: bytes, codec: int) -> ext/kafka/wire::KafkaProduceResp`
Encodes a single `(key, val)` record as an idempotent or transactional RecordBatch v2 (with
`producer_id`, `producer_epoch`, `next_seq`, `is_tx = st.in_txn`, and any codec `0..=4`), sends
it with `acks = -1`, and advances `st.next_seq` on success.
- When `not conn.ok`, returns `not result.ok`

### `kafka_end_txn(conn: KafkaConn, st: KafkaProducerState, committed: bool) -> bool`
Commits (`committed = true`) or aborts (`committed = false`) the active transaction via
`EndTxn` v0 and clears `st.in_txn` on success.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live transactional coordinator RPC; covered by live container & E2E suites`

### `kafka_fetch_isolated(conn: KafkaConn, topic: bytes, partition: int, fetch_offset: int, max_bytes: int, max_wait_ms: int, read_committed: bool) -> KafkaFetchResult`
Executes `Fetch` v10 with `ISOLATION_READ_COMMITTED` (`1`) when `read_committed` is `true`
(or `0` otherwise), skipping control batches (`isControlBatch`) and filtering any batches
belonging to broker-reported `aborted_transactions` before decoding into `KRB1`.
- When `not conn.ok`, returns `not result.ok`
