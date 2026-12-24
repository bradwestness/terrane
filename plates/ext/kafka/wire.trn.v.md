# ext/kafka/wire

Pure-Terrane, Z3-verified Apache Kafka binary wire protocol encoders and decoders for 15 core
Kafka APIs: `ApiVersions` (18), `Metadata` (3), `ListOffsets` (2), `Produce` (0), `Fetch` (1),
`SaslHandshake` (17), `SaslAuthenticate` (36), `FindCoordinator` (10), `JoinGroup` (11),
`SyncGroup` (14), `Heartbeat` (12), `LeaveGroup` (13), `OffsetFetch` (9), `OffsetCommit` (8),
and KIP-848 `ConsumerGroupHeartbeat` (68, flexible/compact encoding).

## Constants
- `API_PRODUCE = 0`
- `API_FETCH = 1`
- `API_LIST_OFFSETS = 2`
- `API_METADATA = 3`
- `API_OFFSET_COMMIT = 8`
- `API_OFFSET_FETCH = 9`
- `API_FIND_COORDINATOR = 10`
- `API_JOIN_GROUP = 11`
- `API_HEARTBEAT = 12`
- `API_LEAVE_GROUP = 13`
- `API_SYNC_GROUP = 14`
- `API_SASL_HANDSHAKE = 17`
- `API_API_VERSIONS = 18`
- `API_INIT_PRODUCER_ID = 22`
- `API_ADD_PARTITIONS_TO_TXN = 24`
- `API_END_TXN = 26`
- `API_SASL_AUTHENTICATE = 36`
- `API_CONSUMER_GROUP_HEARTBEAT = 68`
- `COORD_GROUP = 0`
- `COORD_TXN = 1`
- `ISOLATION_READ_UNCOMMITTED = 0`
- `ISOLATION_READ_COMMITTED = 1`
- `OFFSET_EARLIEST = -2`
- `OFFSET_LATEST = -1`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `encode_api_versions_req(corr_id: int, client_id: bytes) -> bytes`
Encodes a Kafka `ApiVersions` v0 request frame (4-byte big-endian length prefix + header v1).
- Returns `len(result) >= 14`

| corr_id | client_id | returns |
| --- | --- | --- |
| 1 | "trn" | "\x00\x00\x00\x0d\x00\x12\x00\x00\x00\x00\x00\x01\x00\x03trn" |

### `decode_api_versions_err(resp: bytes) -> int`
Decodes the top-level `error_code` from an `ApiVersions` v0 response body (`[corr_id][err_code]...`),
returning `-1` on truncation.

| resp | returns |
| --- | --- |
| "" | -1 |
| "\x00\x00\x00\x01\x00\x00\x00\x00\x00\x01\x00\x12\x00\x00\x00\x03" | 0 |

### `decode_api_versions_max(resp: bytes, api_key: int) -> int`
Returns the broker's maximum supported version for `api_key` from an `ApiVersions` v0 response,
or `-1` if absent or malformed.

| resp | api_key | returns |
| --- | --- | --- |
| "" | 18 | -1 |
| "\x00\x00\x00\x01\x00\x00\x00\x00\x00\x01\x00\x12\x00\x00\x00\x03" | 18 | 3 |
| "\x00\x00\x00\x01\x00\x00\x00\x00\x00\x01\x00\x12\x00\x00\x00\x03" | 68 | -1 |

### `encode_metadata_req(corr_id: int, client_id: bytes, topic: bytes) -> bytes`
Encodes a Kafka `Metadata` v1 request for `topic` (or all topics when `topic` is empty).
- Returns `len(result) >= 18`

| corr_id | client_id | topic | returns |
| --- | --- | --- | --- |
| 2 | "t" | "ev" | "\x00\x00\x00\x13\x00\x03\x00\x01\x00\x00\x00\x02\x00\x01t\x00\x00\x00\x01\x00\x02ev" |

### `decode_metadata_resp(resp: bytes) -> KafkaMetaResp`
Decodes a `Metadata` v1 response extracting the first broker (`host`, `port`, `node_id`) and
first topic's `error_code`, `partition_count`, and partition-0 `leader_id`.
- When `len(resp) < 4`, returns `not result.ok`

### `decode_metadata_partition_leader(resp: bytes, topic: bytes, partition: int) -> KafkaCoordResp`
Resolves the leader broker `(node_id, host, port)` for `(topic, partition)` from a multi-broker
`Metadata` v1 response (matching exact `topic` when non-empty and exact `partition`, then looking
up `leader_id` across all advertised brokers).
- When `len(resp) < 8`, returns `not result.ok`

### `is_retriable_leader_error(err_code: int) -> bool`
Returns `true` iff `err_code` indicates a retriable partition-leader metadata redirect
(`3` UNKNOWN_TOPIC_OR_PARTITION, `5` LEADER_NOT_AVAILABLE, `6` NOT_LEADER_OR_FOLLOWER,
`7` REQUEST_TIMED_OUT, or `9` REPLICA_NOT_AVAILABLE).

| err_code | returns |
| --- | --- |
| 0 | false |
| 3 | true |
| 5 | true |
| 6 | true |
| 7 | true |
| 9 | true |
| 16 | false |

### `is_retriable_coord_error(err_code: int) -> bool`
Returns `true` iff `err_code` indicates a retriable group-coordinator redirect
(`14` COORDINATOR_LOAD_IN_PROGRESS, `15` COORDINATOR_NOT_AVAILABLE, or `16` NOT_COORDINATOR).

| err_code | returns |
| --- | --- |
| 0 | false |
| 6 | false |
| 14 | true |
| 15 | true |
| 16 | true |

### `encode_list_offsets_req(corr_id: int, client_id: bytes, topic: bytes, partition: int, timestamp: int) -> bytes`
Encodes a Kafka `ListOffsets` v2 request (`OFFSET_EARLIEST = -2`, `OFFSET_LATEST = -1`).
- Returns `len(result) >= 35`

### `decode_list_offsets_resp(resp: bytes) -> KafkaOffsetResp`
Decodes a `ListOffsets` v2 response returning `ok`, `error_code`, `offset`, and `timestamp`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_produce_req(corr_id: int, client_id: bytes, topic: bytes, partition: int, acks: int, timeout_ms: int, batch_bytes: bytes) -> bytes`
Encodes a Kafka `Produce` v7 request (KIP-110 ZSTD capable) carrying a RecordBatch v2 payload.
- Returns `len(result) >= 34`

### `decode_produce_resp(resp: bytes) -> KafkaProduceResp`
Decodes a `Produce` v7 response returning `ok`, `error_code`, and `base_offset`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_fetch_req(corr_id: int, client_id: bytes, topic: bytes, partition: int, fetch_offset: int, max_bytes: int, max_wait_ms: int) -> bytes`
Encodes a Kafka `Fetch` v10 request (KIP-110 ZSTD capable) for a single `(topic, partition)` at `fetch_offset`.
- Returns `len(result) >= 64`

### `decode_fetch_resp(resp: bytes) -> KafkaFetchResp`
Decodes a `Fetch` v10 response returning `ok`, `error_code`, `high_watermark`, and raw
`records` bytes (RecordBatch v2 payload).
- When `len(resp) < 4`, returns `not result.ok`

### `encode_sasl_handshake_req(corr_id: int, client_id: bytes, mechanism: bytes) -> bytes`
Encodes a `SaslHandshake` v1 request for `mechanism` (`PLAIN`, `SCRAM-SHA-256`, `SCRAM-SHA-512`,
or `OAUTHBEARER`).
- Returns `len(result) >= 16`

| corr_id | client_id | mechanism | returns |
| --- | --- | --- | --- |
| 3 | "t" | "PLAIN" | "\x00\x00\x00\x12\x00\x11\x00\x01\x00\x00\x00\x03\x00\x01t\x00\x05PLAIN" |

### `decode_sasl_handshake_err(resp: bytes) -> int`
Decodes the `error_code` from a `SaslHandshake` v1 response, or `-1` on truncation.

| resp | returns |
| --- | --- |
| "" | -1 |
| "\x00\x00\x00\x03\x00\x00\x00\x00\x00\x01\x00\x05PLAIN" | 0 |

### `encode_sasl_auth_req(corr_id: int, client_id: bytes, auth_bytes: bytes) -> bytes`
Encodes a `SaslAuthenticate` v1 request frame carrying SASL token bytes.
- Returns `len(result) >= 18`

### `decode_sasl_auth_resp(resp: bytes) -> KafkaSaslResp`
Decodes a `SaslAuthenticate` v1 response returning `ok`, `error_code`, `error_msg`, and
server challenge/final `auth_bytes`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_find_coordinator_req(corr_id: int, client_id: bytes, group_id: bytes) -> bytes`
Encodes a `FindCoordinator` v1 request (`key_type = 0` consumer group).
- Returns `len(result) >= 17`

### `decode_find_coordinator_resp(resp: bytes) -> KafkaCoordResp`
Decodes a `FindCoordinator` v1 response returning `ok`, `error_code`, `node_id`, `host`, `port`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_join_group_req(corr_id: int, client_id: bytes, group_id: bytes, member_id: bytes, topic: bytes, session_ms: int) -> bytes`
Encodes a classic `JoinGroup` v2 request subscribing to `topic` with the `"range"` consumer
assignor protocol.
- Returns `len(result) >= 40`

### `decode_join_group_resp(resp: bytes) -> KafkaJoinResp`
Decodes a `JoinGroup` v2 response returning `ok`, `error_code`, `generation_id`, `leader_id`,
and `member_id`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_sync_group_req(corr_id: int, client_id: bytes, group_id: bytes, generation_id: int, member_id: bytes, topic: bytes, assign_partition: int) -> bytes`
Encodes a classic `SyncGroup` v1 request (sending a self-assignment when `assign_partition >= 0`,
or empty assignments list for followers).
- Returns `len(result) >= 26`

### `decode_sync_group_resp(resp: bytes) -> KafkaSyncResp`
Decodes a `SyncGroup` v1 response extracting `error_code` and assigned `(topic, partition)`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_heartbeat_req(corr_id: int, client_id: bytes, group_id: bytes, generation_id: int, member_id: bytes) -> bytes`
Encodes a classic `Heartbeat` v1 request.
- Returns `len(result) >= 22`

### `decode_throttle_err(resp: bytes) -> int`
Decodes `[corr_id][throttle_ms][error_code]` from `Heartbeat` v1 or `LeaveGroup` v1 responses,
returning `-1` on truncation.

| resp | returns |
| --- | --- |
| "" | -1 |
| "\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00" | 0 |

### `encode_leave_group_req(corr_id: int, client_id: bytes, group_id: bytes, member_id: bytes) -> bytes`
Encodes a classic `LeaveGroup` v1 request.
- Returns `len(result) >= 18`

### `encode_offset_fetch_req(corr_id: int, client_id: bytes, group_id: bytes, topic: bytes, partition: int) -> bytes`
Encodes an `OffsetFetch` v3 request for `(group_id, topic, partition)`.
- Returns `len(result) >= 28`

### `decode_offset_fetch_resp(resp: bytes) -> KafkaOffsetResp`
Decodes an `OffsetFetch` v3 response returning `ok`, `error_code`, and `committed_offset`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_offset_commit_req(corr_id: int, client_id: bytes, group_id: bytes, generation_id: int, member_id: bytes, topic: bytes, partition: int, offset: int) -> bytes`
Encodes an `OffsetCommit` v3 request committing `offset` for `(topic, partition)`.
- Returns `len(result) >= 44`

### `decode_offset_commit_err(resp: bytes) -> int`
Decodes the partition `error_code` from an `OffsetCommit` v3 response, returning `-1` on truncation.

| resp | returns |
| --- | --- |
| "" | -1 |
| "\x00\x00\x00\x09\x00\x00\x00\x00\x00\x00\x00\x01\x00\x01t\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00" | 0 |

### `encode_kip848_heartbeat_req(corr_id: int, client_id: bytes, group_id: bytes, member_id: bytes, member_epoch: int, topic: bytes, rebalance_ms: int) -> bytes`
Encodes a KIP-848 `ConsumerGroupHeartbeat` (API 68 v0, Header v2 flexible/compact encoding)
request to join (`member_epoch = 0`), heartbeat (`member_epoch > 0`), or leave
(`member_epoch = -1`).
- Returns `len(result) >= 26`

### `decode_kip848_heartbeat_resp(resp: bytes) -> KafkaKip848Resp`
Decodes a KIP-848 `ConsumerGroupHeartbeat` v0 flexible response returning `ok`, `error_code`,
`member_id`, `member_epoch`, `heartbeat_interval_ms`, and assigned `partition`.
- When `len(resp) < 4`, returns `not result.ok`

### `encode_find_coordinator_typed_req(corr_id: int, client_id: bytes, key: bytes, key_type: int) -> bytes`
Encodes a `FindCoordinator` v1 request with explicit `key_type` (`COORD_GROUP = 0` or `COORD_TXN = 1`).
- Returns `len(result) >= 17`

### `encode_init_producer_id_req(corr_id: int, client_id: bytes, transactional_id: bytes, txn_timeout_ms: int) -> bytes`
Encodes an `InitProducerId` v0 (API 22) request (nullable `transactional_id` for idempotent-only
producers when empty, or non-null for transactional producers).
- Returns `len(result) >= 20`

### `decode_init_producer_id_resp(resp: bytes) -> KafkaInitPidResp`
Decodes an `InitProducerId` v0 response returning `ok`, `error_code`, `producer_id`, and `producer_epoch`.
- When `len(resp) < 20`, returns `not result.ok`

### `encode_add_partitions_to_txn_req(corr_id: int, client_id: bytes, transactional_id: bytes, producer_id: int, producer_epoch: int, topic: bytes, partition: int) -> bytes`
Encodes an `AddPartitionsToTxn` v0 (API 24) request registering `(topic, partition)` in the
active transaction.
- Returns `len(result) >= 38`

### `decode_add_partitions_to_txn_err(resp: bytes) -> int`
Decodes the partition `error_code` from an `AddPartitionsToTxn` v0 response, returning `-1` on
truncation.

| resp | returns |
| --- | --- |
| "" | -1 |
| "\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x01t\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00" | 0 |

### `encode_end_txn_req(corr_id: int, client_id: bytes, transactional_id: bytes, producer_id: int, producer_epoch: int, committed: bool) -> bytes`
Encodes an `EndTxn` v0 (API 26) request (`committed = true` to commit, `false` to abort).
- Returns `len(result) >= 27`

### `encode_produce_tx_req(corr_id: int, client_id: bytes, transactional_id: bytes, topic: bytes, partition: int, acks: int, timeout_ms: int, batch_bytes: bytes) -> bytes`
Encodes a Kafka `Produce` v7 request carrying an optional `transactional_id` (`-1` null when empty)
and RecordBatch v2 payload.
- Returns `len(result) >= 34`

### `encode_fetch_isolated_req(corr_id: int, client_id: bytes, topic: bytes, partition: int, fetch_offset: int, max_bytes: int, max_wait_ms: int, isolation_level: int) -> bytes`
Encodes a Kafka `Fetch` v10 request with explicit `isolation_level` (`0 = READ_UNCOMMITTED`,
`1 = READ_COMMITTED`).
- Returns `len(result) >= 64`

### `decode_fetch_aborted_pids(resp: bytes) -> bytes`
Extracts the `aborted_transactions` `[producer_id: i64_be][first_offset: i64_be]` entries from
a `Fetch` v10 response as packed 16-byte big-endian pairs (empty if none or invalid).
- When `len(resp) < 18`, returns `len(result) == 0`

| resp | returns |
| --- | --- |
| "" | "" |
| "\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x01t\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x00" | "\x00\x00\x00\x00\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00\x02" |
