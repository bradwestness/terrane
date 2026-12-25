# NoSQL, Analytics, Search & Object Storage

Terrane provides native, zero-C-dependency clients for caching, document stores, wide-column & OLAP engines, time-series, vector search, full-text search, and S3-compatible object storage — with **CEL filter pushdown** unified across MongoDB, Cassandra, ClickHouse, DynamoDB, Qdrant, and Elasticsearch/OpenSearch.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Plate / Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/redis/{client,pool,resp}` | `alloc, clock, fs, net, rng` | Native RESP3/RESP2 client over TCP or TLS 1.3 (`rediss://`), single-write pipelining, Pub/Sub, connection pooling, and distributed fixed-window rate limiting |
| `ext/mongo/{client,bson,wire,cel}` | `alloc, clock, fs, net, rng` | Native MongoDB `OP_MSG` + `OP_COMPRESSED` (Zstd) client, TLS 1.3, `SCRAM-SHA-256`, BSON builder/reader, and CEL -> BSON filter compilation |
| `ext/cassandra/{client,cql}` | `alloc, clock, fs, net, rng` | Native CQL v4/v5 binary protocol client over TCP/TLS 1.3 with prepared statements, batches, consistency levels, and `cassandra_query_cel` |
| `ext/clickhouse/{client,format}` | `alloc, clock, fs, net, rng` | ClickHouse HTTP client with TLS 1.3, Zstd compression, `JSONEachRow` & `RowBinary` bulk inserts, parameterized queries, and `ch_query_cel` |
| `ext/dynamodb/{client,codec}` | `alloc, clock, fs, http, net, rng` | AWS SigV4-signed DynamoDB client (`CreateTable`, `PutItem`, `GetItem`, `DeleteItem`, `Query`, `Scan`, `ddb_scan_cel`) and attribute JSON flattener |
| `ext/influxdb/{client,line}` | `alloc, clock, fs, http, net, rng` | InfluxDB v2 Line Protocol encoder/writer (`influx_point_*`, `influx_write_lp`) and Flux query runner (`influx_query_flux`) |
| `ext/qdrant/{client,cel}` | `alloc, clock, fs, http, net, rng` | Qdrant vector database client (`CreateCollection`, `UpsertPoint`, `Search`, `DeletePoint`) with `qdrant_search_cel` payload filtering |
| `ext/search/{client,cel}` | `alloc, clock, fs, http, net, rng` | Elasticsearch / OpenSearch REST client (index/get/delete/bulk/refresh) with `es_search_cel` Query DSL compilation |
| `ext/s3/{client,xml}` | `alloc, clock, fs, http, net, rng` | AWS S3, Cloudflare R2, MinIO & S3-compatible client with SigV4 signing, `PutObject`/`GetObject`/`HeadObject`/`DeleteObject`/`ListObjectsV2`, and `s3_presign_get` |

---

## 1. Redis / Valkey (`ext/redis`)

Native RESP3 (with RESP2 fallback), pipelining, Pub/Sub, pooling, and atomic fixed-window rate limiting:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/redis/client as rd)
(use ext/redis/pool as rdp)
(use ext/tls/conn as tls)

(let cfg0 (call rd::redis_config_tls "redis.internal" 6379 (call tls::tls_config_default)))
(let cfg  (call rd::redis_config_with_auth cfg0 "default" password 0))
(let conn (call rd::redis_connect cfg))

; Basic KV, TTL, hashes, lists
(do (call rd::redis_set_ex conn "session:42" "{\"user\":\"ada\"}" 3600))
(let val (call rd::redis_get conn "session:42"))

; Single-write pipelining
(let p (call rd::pipe_new))
(do (call rd::pipe_incr p "hits:home"))
(do (call rd::pipe_get p "session:42"))
(let pipe_res (call rd::pipe_exec conn p))
(do (call rd::redis_close conn))

; Pooled distributed rate limiter (e.g., 100 requests / 60s per API key)
(let pool (call rdp::redis_pool_new cfg 8))
(let allowed (call rdp::redis_rate_limit_allow pool "rl:api:key_9" 100 60))
(do (call rdp::redis_pool_close pool))
```

</details>

---

## 2. MongoDB (`ext/mongo`)

Speaks `OP_MSG` directly over TCP or TLS 1.3 with `SCRAM-SHA-256` authentication, negotiated Zstd wire compression, typed BSON encoding, and **CEL-to-BSON** queries:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/mongo/client as mg)
(use ext/mongo/bson as bson)

(let cfg0 (call mg::mongo_config_default "127.0.0.1" 27017))
(let cfg1 (call mg::mongo_config_with_auth cfg0 "admin" "app" password))
(let cfg2 (call mg::mongo_config_with_zstd cfg1 true))
(let conn (call mg::mongo_connect cfg2))

; Build a BSON document and insert
(let b0 (call bson::bson_put_str "" "sku" "TRN-100"))
(let b1 (call bson::bson_put_i64 b0 "stock" 42))
(let doc (call bson::bson_finish b1))
(let _ins (call mg::mongo_insert_one conn "shop" "inventory" doc))

; Query, update, or delete using CEL compiled to BSON ($and/$gte/$eq/$regex)
(let found (call mg::mongo_find_cel conn "shop" "inventory" "sku == 'TRN-100' && stock >= 10" 20))
(do (call mg::mongo_close conn))
```

</details>

---

## 3. Apache Cassandra & ScyllaDB (`ext/cassandra`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/cassandra/client as cas)

(let cfg0 (call cas::cassandra_config_default "127.0.0.1" 9042 "metrics" "cassandra" password))
(let conn (call cas::cassandra_connect cfg0))
(let res (call cas::cassandra_query_cel conn "events" "id,kind,val" "id:int,kind:str,val:int"
           "kind == 'click' && val > 5" true 100))
(let rows (call cas::cassandra_row_count res))
(do (call cas::cassandra_close conn))
```

</details>

---

## 4. ClickHouse (`ext/clickhouse`)

Optimized for high-volume OLAP ingestion (`JSONEachRow` and `RowBinary`) and Zstd-compressed analytics queries:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/clickhouse/client as ch)

(let cfg0 (call ch::ch_config_default "127.0.0.1" 8123 "analytics" "default" password))
(let cfg  (call ch::ch_config_with_zstd cfg0 true))

; Bulk NDJSON insert
(let _ins (call ch::ch_insert_json_each_row cfg "pageviews"
            "{\"path\":\"/\",\"ms\":12}\n{\"path\":\"/docs\",\"ms\":8}\n"))

; CEL-filtered analytics query
(let res (call ch::ch_query_cel cfg "pageviews" "path,ms" "path:str,ms:int"
           "ms < 50" "ms ASC" 100))
```

</details>

---

## 5. Amazon DynamoDB (`ext/dynamodb`)

Uses built-in AWS Signature Version 4 (`std/crypto/sigv4`) with optional STS session tokens:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/dynamodb/client as ddb)
(use ext/dynamodb/codec as ddc)

(let cfg (call ddb::ddb_config_default "https://dynamodb.us-east-1.amazonaws.com" "us-east-1" access_key secret_key))
(let _put (call ddb::ddb_put_item cfg "orders" "{\"pk\":{\"S\":\"ord_1\"},\"total\":{\"N\":\"250\"}}"))
(let hit  (call ddb::ddb_get_item cfg "orders" "{\"pk\":{\"S\":\"ord_1\"}}"))
(let hits (call ddb::ddb_scan_cel cfg "orders" "total >= 100" 50))
```

</details>

---

## 6. InfluxDB (`ext/influxdb`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/influxdb/client as inf)
(use ext/influxdb/line as lp)

(let cfg (call inf::influx_config_default "http://127.0.0.1:8086" "my-org" "telemetry" api_token))
(let point (call lp::influx_point_i64 "cpu" "host=web01,region=us-east" "pct" 42 1735128000000000000))
(let _w (call inf::influx_write_lp cfg point))
(let q  (call inf::influx_query_flux cfg "from(bucket:\"telemetry\") |> range(start:-1h)"))
```

</details>

---

## 7. Vector Search (`ext/qdrant`) & Full-Text Search (`ext/search`)

### Qdrant (`ext/qdrant`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/qdrant/client as qd)

(let cfg0 (call qd::qdrant_config_default "http://127.0.0.1:6333"))
(let cfg  (call qd::qdrant_config_with_api_key cfg0 api_key))
(let _c (call qd::qdrant_create_collection cfg "docs" 4 "Cosine"))
(let _u (call qd::qdrant_upsert_point cfg "docs" 1 "[0.1,0.2,0.3,0.4]" "{\"lang\":\"terrane\",\"public\":true}"))
(let res (call qd::qdrant_search_cel cfg "docs" "[0.1,0.2,0.3,0.4]" "lang == 'terrane' && public == true" 5))
```

</details>

### Elasticsearch / OpenSearch (`ext/search`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/search/client as es)

(let cfg (call es::es_config_with_api_key (call es::es_config_default "https://search.internal:9200") api_key))
(let _idx (call es::es_index_doc cfg "articles" "a1" "{\"title\":\"Terrane\",\"views\":1200}"))
(let _ref (call es::es_refresh cfg "articles"))
(let hits (call es::es_search_cel cfg "articles" "views >= 500" 10))
```

</details>

---

## 8. S3-Compatible Object Storage (`ext/s3`)

Works against AWS S3, Cloudflare R2, MinIO, GCS S3-interop, and LocalStack with SigV4 request signing and presigned URLs:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/s3/client as s3)
(use ext/s3/xml as s3x)

(let cfg (call s3::s3_config_default "https://s3.us-east-1.amazonaws.com" "us-east-1" access_key secret_key))
(let _put (call s3::s3_put_object cfg "my-bucket" "reports/2026.json" "application/json" "{\"ok\":true}"))
(let obj  (call s3::s3_get_object cfg "my-bucket" "reports/2026.json"))
(let lst  (call s3::s3_list_objects_v2 cfg "my-bucket" "reports/" 100))
(let keys (call s3x::s3_parse_list_keys (get lst body)))
(let url  (call s3::s3_presign_get cfg "my-bucket" "reports/2026.json" 900)) ; 15-minute presigned GET URL
```

</details>

---

**Prev:** [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[Messaging & Event Streaming|Ext-Messaging-and-Streaming]]
