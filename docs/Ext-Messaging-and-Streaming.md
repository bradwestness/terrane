# Messaging & Event Streaming

Terrane provides native, pure-Terrane binary/protocol clients for **Apache Kafka / Redpanda / Confluent Cloud** (`ext/kafka`), **NATS & JetStream** (`ext/nats`), and **AMQP 0-9-1 / RabbitMQ** (`ext/amqp`) — all over pure-Terrane TLS 1.3 (`ext/tls`) with zero `librdkafka` or C client dependencies.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Plate / Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/kafka/{client,cluster,batch,codec,sasl,wire}` | `alloc, clock, fs, net, rng` | Kafka wire protocol: multi-broker leader & coordinator routing (`cluster`), RecordBatch v2 with `none`/`gzip`/`snappy`/`lz4`/`zstd` compression, SASL (`PLAIN`, `SCRAM-SHA-256`, `SCRAM-SHA-512`, `OAUTHBEARER`), consumer groups (classic + KIP-848), and idempotent/transactional producers (`read_committed`) |
| `ext/nats/{client,proto}` | `alloc, clock, fs, net, rng` | Core NATS pub/sub/request-reply, headers (`HPUB`), TLS 1.3 (STARTTLS or `tls_first`), CEL message filtering (`nats_next_msg_cel`), and JetStream streams & pull/ack consumers |
| `ext/amqp/{client,wire}` | `alloc, clock, fs, net, rng` | AMQP 0-9-1 / RabbitMQ exchanges, queues, bindings, QoS prefetch, publisher confirms (`amqp_confirm_select`), push/pull consumers, `ack`/`nack`, TLS 1.3, and CEL message filtering (`amqp_consume_next_cel`) |

---

## 1. Apache Kafka, Redpanda & Confluent (`ext/kafka`)

### Multi-Broker Cluster Client (`ext/kafka/cluster`)

Prefer `ext/kafka/cluster` for production workloads — it discovers partition leaders and group coordinators from your bootstrap broker and routes `produce`, `fetch`, and consumer-group RPCs to the right broker automatically:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/kafka/client as kf)
(use ext/kafka/cluster as kcl)
(use ext/tls/conn as tls)

; Configure TLS 1.3 + SASL SCRAM-SHA-256 (also supports PLAIN, SCRAM-SHA-512, OAUTHBEARER)
(let cfg0 (call kf::kafka_config_tls "pkc-xxxx.us-east-1.aws.confluent.cloud" 9092 (call tls::tls_config_default)))
(let cfg  (call kf::kafka_config_with_scram_sha256 cfg0 api_key api_secret))

(let cl (call kcl::kafka_cluster_connect cfg))

; Produce a zstd-compressed record (codec: 0=none, 1=gzip, 2=snappy, 3=lz4, 4=zstd)
(let pr (call kcl::kafka_cluster_produce_one cl "orders" 0 "ord-42" "{\"total\":99}" 4))

; Consume via a consumer group (use_kip848=false for classic JoinGroup/SyncGroup, true for KIP-848)
(let cons (call kf::kafka_consumer_new "billing-workers" "orders" 0 false))
(if (call kcl::kafka_cluster_consumer_join cl cons)
  (then
    (let fetched (call kcl::kafka_cluster_consumer_poll cl cons 65536 1000))
    (do (call kcl::kafka_cluster_consumer_commit cl cons))
    (do (call kcl::kafka_cluster_consumer_leave cl cons))))

(do (call kcl::kafka_cluster_close cl))
```

</details>

### Transactional Producer & `read_committed` Consumption

Use `kafka_init_producer_id` -> `kafka_begin_txn` -> `kafka_add_partition_to_txn` -> `kafka_produce_tx_one` -> `kafka_end_txn(conn, st, true)` for atomic multi-partition writes, and `kafka_fetch_isolated(..., true)` on consumers to skip aborted transaction batches.

### Decoding Record Batches (`ext/kafka/batch`)

`ext/kafka/batch` is `Only: alloc` and decodes fetched RecordBatch v2 payloads (including headers, keys, values, offsets, and timestamps) with CRC-32C verification via `batch_decode`, `batch_record_count`, `batch_record_key`, `batch_record_value`, `batch_record_offset`, and `batch_record_header_key`/`val`.

---

## 2. NATS & JetStream (`ext/nats`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/nats/client as nats)
(use ext/tls/conn as tls)

; Connect over TCP or TLS 1.3 (set tls_first=true for NATS 2.10+ handshake-first TLS)
(let cfg0 (call nats::nats_config_tls "nats.internal" 4222 (call tls::tls_config_default) false))
(let cfg  (call nats::nats_config_with_auth cfg0 "svc" password ""))
(let conn (call nats::nats_connect cfg))

; Core NATS pub/sub & request-reply
(let sid (call nats::nats_subscribe conn "jobs.*" "workers"))
(do (call nats::nats_publish conn "jobs.resize" "{\"id\":7,\"w\":640}"))
(let msg (call nats::nats_next_msg_cel conn "w >= 320" 16)) ; skips non-matching JSON payloads

; Durable JetStream stream + pull consumer + explicit ack
(do (call nats::nats_js_create_stream conn "EVENTS" "events.>"))
(let ack (call nats::nats_js_publish conn "events.signup" "{\"user\":\"ada\"}"))
(do (call nats::nats_js_create_pull_consumer conn "EVENTS" "mailer" "events.signup"))
(let jmsg (call nats::nats_js_pull_next conn "EVENTS" "mailer"))
(do (call nats::nats_js_ack conn jmsg))

(do (call nats::nats_close conn))
```

</details>

---

## 3. AMQP 0-9-1 / RabbitMQ (`ext/amqp`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/amqp/client as amqp)
(use ext/tls/conn as tls)

(let cfg (call amqp::amqp_config_tls "rmq.internal" 5671 "/" "app" password (call tls::tls_config_default)))
(let conn (call amqp::amqp_connect cfg))

; Enable publisher confirms, declare durable topology, and publish
(do (call amqp::amqp_confirm_select conn))
(do (call amqp::amqp_exchange_declare conn "events" "topic" true))
(let qname (call amqp::amqp_queue_declare conn "emails" true))
(do (call amqp::amqp_queue_bind conn qname "events" "user.created"))
(do (call amqp::amqp_publish conn "events" "user.created" "application/json" "{\"id\":42}"))

; Consume with prefetch QoS, optional CEL filter, and explicit ack/nack
(do (call amqp::amqp_basic_qos conn 10))
(do (call amqp::amqp_basic_consume conn "emails" "worker-1" false))
(let deliv (call amqp::amqp_consume_next_cel conn "id > 0" 8 false))
(do (call amqp::amqp_ack conn (get deliv delivery_tag)))

(do (call amqp::amqp_close conn))
```

</details>

---

**Prev:** [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[Browser Wasm & Web Platform APIs|Ext-Browser-Wasm]]
