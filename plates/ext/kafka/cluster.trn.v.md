# ext/kafka/cluster

Pure-Terrane, Z3-verified **multi-broker Kafka cluster router** built on `ext/kafka/wire` and
`ext/kafka/client` (supporting Confluent Cloud, AWS MSK, and multi-broker KRaft clusters).
Connects to a bootstrap broker over TCP or TLS 1.3 + SASL (`PLAIN`/`SCRAM-SHA-256`/`SCRAM-SHA-512`/
`OAUTHBEARER`), dynamically routes `Produce`, `Fetch`, and `ListOffsets` to each partition's
advertised leader broker via `Metadata`, routes consumer-group RPCs (`JoinGroup`/`SyncGroup`/
`Heartbeat`/`OffsetFetch`/`OffsetCommit`/`LeaveGroup`/KIP-848 `ConsumerGroupHeartbeat`) to the
group coordinator via `FindCoordinator`, and automatically refreshes metadata and retries on
`NOT_LEADER_OR_FOLLOWER`, `LEADER_NOT_AVAILABLE`, `UNKNOWN_TOPIC_OR_PARTITION`, and
`NOT_COORDINATOR` redirects.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500

## Guidance
- Preferred production Kafka client: auto-discovers partition leaders and consumer-group coordinators from a bootstrap broker over TLS 1.3 + SASL (`PLAIN`, `SCRAM-SHA-256`, `SCRAM-SHA-512`, `OAUTHBEARER`). Use `ext/kafka/batch::batch_decode` to read fetched record payloads.

## Behavior

### `kafka_cluster_connect(cfg: ext/kafka/client::KafkaConfig) -> KafkaCluster`
Connects to the bootstrap broker described by `cfg` (inheriting TLS 1.3 and SASL settings for
all subsequent leader and coordinator broker connections). Fails closed on invalid port or
bootstrap handshake failure.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `kafka_cluster_is_open(cl: KafkaCluster) -> bool`
Returns `true` iff the cluster bootstrap connection is open and healthy.
- Returns `result == cl.ok`

### `kafka_cluster_last_error(cl: KafkaCluster) -> bytes`
Returns the last transport, routing, or broker error recorded on `cl`.
- Unchecked: `trivial field accessor on KafkaCluster; covered by multi-broker E2E suite`

### `kafka_cluster_leader_host(cl: KafkaCluster) -> bytes`
Returns the host of the currently cached partition-leader broker connection (or `""` if none).
- Unchecked: `trivial field accessor on KafkaCluster; covered by multi-broker E2E suite`

### `kafka_cluster_leader_port(cl: KafkaCluster) -> int`
Returns the TCP port of the currently cached partition-leader broker connection (or `0` if none).
- Unchecked: `trivial field accessor on KafkaCluster; covered by multi-broker E2E suite`

### `kafka_cluster_coord_host(cl: KafkaCluster) -> bytes`
Returns the host of the currently cached group-coordinator broker connection (or `""` if none).
- Unchecked: `trivial field accessor on KafkaCluster; covered by multi-broker E2E suite`

### `kafka_cluster_coord_port(cl: KafkaCluster) -> int`
Returns the TCP port of the currently cached group-coordinator broker connection (or `0` if none).
- Unchecked: `trivial field accessor on KafkaCluster; covered by multi-broker E2E suite`

### `kafka_cluster_close(cl: KafkaCluster) -> unit`
Closes cached leader, coordinator, and bootstrap connections and marks `cl` closed.
- Returns `not cl.ok`
- Unchecked: `performs live TCP/TLS socket teardown across broker connections`

### `kafka_cluster_route_partition(cl: KafkaCluster, topic: bytes, partition: int) -> ext/kafka/wire::KafkaCoordResp`
Queries `Metadata` on the bootstrap broker for `(topic, partition)` and ensures `cl.leader_conn`
is connected (with inherited TLS/SASL) to the advertised partition leader `(host, port)`.
- Returns `cl.ok == old(cl.ok)`
- When `not cl.ok`, returns `not result.ok`

### `kafka_cluster_route_coordinator(cl: KafkaCluster, group_id: bytes) -> ext/kafka/wire::KafkaCoordResp`
Queries `FindCoordinator` on the bootstrap broker for `group_id` and ensures `cl.coord_conn` is
connected (with inherited TLS/SASL) to the advertised group coordinator `(host, port)`.
- Returns `cl.ok == old(cl.ok)`
- When `not cl.ok`, returns `not result.ok`

### `kafka_cluster_produce_one(cl: KafkaCluster, topic: bytes, partition: int, key: bytes, val: bytes, codec: int) -> ext/kafka/wire::KafkaProduceResp`
Routes `(topic, partition)` to its leader broker and produces a single RecordBatch v2 message
using `codec` (`CODEC_NONE`, `CODEC_GZIP`, `CODEC_ZSTD`), automatically refreshing `Metadata`,
reconnecting to the new leader, and retrying up to 3 times on retriable leader redirects
(`NOT_LEADER_OR_FOLLOWER`, `LEADER_NOT_AVAILABLE`, `UNKNOWN_TOPIC_OR_PARTITION`).
- When `not cl.ok`, returns `not result.ok`

### `kafka_cluster_fetch(cl: KafkaCluster, topic: bytes, partition: int, fetch_offset: int, max_bytes: int, max_wait_ms: int) -> ext/kafka/client::KafkaFetchResult`
Routes `(topic, partition)` to its leader broker and executes `Fetch` v10 with CRC32C + codec
verification, automatically refreshing `Metadata` and retrying on retriable leader redirects.
- When `not cl.ok`, returns `not result.ok`

### `kafka_cluster_consumer_join(cl: KafkaCluster, consumer: ext/kafka/client::KafkaConsumer) -> bool`
Routes `consumer.group_id` to its group coordinator (retrying on `NOT_COORDINATOR` /
`COORDINATOR_NOT_AVAILABLE`), completes classic `JoinGroup`/`SyncGroup` or KIP-848
`ConsumerGroupHeartbeat` and `OffsetFetch` on the coordinator, and falls back to `ListOffsets`
on the partition leader when no committed offset exists.
- When `not cl.ok`, returns `not result`
- Unchecked: `performs multi-broker coordinator + leader join over net effect; covered by E2E suite`

### `kafka_cluster_consumer_poll(cl: KafkaCluster, consumer: ext/kafka/client::KafkaConsumer, max_bytes: int, max_wait_ms: int) -> ext/kafka/client::KafkaFetchResult`
Sends a consumer heartbeat to the routed group coordinator (re-routing on redirect) and fetches
records from the routed partition leader (re-routing on `NOT_LEADER_OR_FOLLOWER`), advancing
`consumer.next_offset` past received records.
- When `not cl.ok`, returns `not result.ok`

### `kafka_cluster_consumer_commit(cl: KafkaCluster, consumer: ext/kafka/client::KafkaConsumer) -> bool`
Commits `consumer.next_offset` to the routed group coordinator, re-routing automatically on
`NOT_COORDINATOR`.
- When `not cl.ok`, returns `not result`
- Unchecked: `performs multi-broker coordinator OffsetCommit over net effect; covered by E2E suite`

### `kafka_cluster_consumer_leave(cl: KafkaCluster, consumer: ext/kafka/client::KafkaConsumer) -> bool`
Leaves the consumer group on the routed group coordinator and clears `consumer.joined`.
- When `not cl.ok`, returns `not result`
- Unchecked: `performs multi-broker coordinator LeaveGroup over net effect; covered by E2E suite`
