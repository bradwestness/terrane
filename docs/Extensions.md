# Extensions (`plates/ext/` & `plates/ffi/`)

**`plates/ext/`** is Terrane's first-party, Z3-verified extensions library (**37 sub-plates, 132 terranes**) covering networking, authentication, CEL policies, Z3-verifiable production rules (`ext/rules`), relational & NoSQL databases, messaging, browser WebAssembly, host lifecycle, observability, resilience, XML processing, Testcontainers, benchmarking, and the Pave web framework — complemented by **`plates/ffi/`** (**14 modules**) for capability-gated native C-ABI / OS / enterprise library bindings.

Every extension is **100% self-hosted in Terrane** with zero ambient authority: you only grant (and only link) the exact capabilities your Plate declares in `_plate.trn.v.md`.

> **Spec-first workflow — you never have to hand-write `.trn`:** As a human author, you declare `## Permissions`, `## Dependencies`, and declarative sections (`## Config`, `## Services`, `## Routes`, `## Assets`, `## Grpc`, `## Behavior`) in `.trn.v.md`. Your AI agent queries these libraries and their embedded `## Guidance` steering directly through [[MCP Compiler Oracle|MCP-Oracle]] (`terrane_std_catalog` with `scope: "all"` / `"ext"` / `"ffi"`) and synthesizes `.trn/` behind the scenes. Any `.trn` snippets in the guides below are tucked inside collapsible **Under the hood** blocks so you can focus on capabilities and contracts first.

---

## Topic Guides

- **[[Pave Web Framework|Pave-Web-Framework]]** (`ext/pave`) — Full 9-page guide for 100% Terrane HATEOAS web apps: routing, compile-time views/layouts, fingerprinted assets, browser Wasm client, forms/flash, auth/CSRF/CSP/OIDC, SSE/WS PubSub, ops & testing.
- **[[Weir Stocks & Flows Framework|Weir]]** (`ext/weir` + `terrane gen weir`) — Z3-verified bounded stocks, flap-free damping valves, Mermaid flowchart topology generator, deterministic what-if simulator, live runtime engine, and zero-Node Pave control-plane UI.
- **[[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]]** (`ext/http`, `ext/tls`, `ext/grpc`, `ext/brotli`) — Zero-alloc multi-core `ext/http/app`, HTTP/1.1 + HTTP/2 client & server, SSE/multipart, WebSockets, pure-Terrane TLS 1.3 & mTLS, gRPC + `## Grpc`, and opt-in Brotli.
- **[[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]]** (`ext/query`, `ext/graphql`, `ext/odata`) — Unified Z3-verified `QueryPlan + CEL1` zero-over-fetching SQL/JSON compiler (`SELECT` projection allowlists, N+1-free batched `IN (...)`), top-level GraphQL SDL + depth/complexity caps + gated introspection, OData v4 `$filter` -> `CEL1` + CSDL `$metadata`, `.http` companions, and fail-closed env-gated Playgrounds.
- **[[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]]** (`ext/auth`, `ext/cel`, `ext/rules`) — JWT/JWS/JWKS (`HS256`/`EdDSA`/`ES256`/`RS256`), AEAD cookie sessions & key rotation, CSRF, OAuth 2.0 PKCE + cached-JWKS OIDC, Azure Entra WLI/Managed Identity, CEL evaluation/HTTP/SQL pushdown, and Z3-verifiable NRules-style production rules (`ext/rules/{core,ruleset,session}`).
- **[[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]]** (`ext/sql`, `ext/postgres`, `ext/mysql`, `ext/mssql`, `ext/sqlite`, `ext/libsql`, `ext/storage`) — Unified TLV parameters, PostgreSQL v3, MySQL 8, SQL Server TDS 8.0 / `FEDAUTH`, embedded AOT SQLite 3.55.0, libSQL/Turso, TTL cache, and CRC-32C WAL KV.
- **[[Hybrid L1/L2 Cache & Backplane|Ext-Cache]]** (`ext/cache`) — FusionCache-style Z3-verified L1 LRU + Fail-Safe cache, cross-pod backplane (`SET`/`REMOVE`/`EXPIRE`/`CLEAR_TAG`) with self-origin loop suppression, L2 circuit breaker, and Redis L2 + Pub/Sub adapter (integrated with `ext/weir/cache`).
- **[[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]]** (`ext/redis`, `ext/mongo`, `ext/cassandra`, `ext/clickhouse`, `ext/dynamodb`, `ext/influxdb`, `ext/qdrant`, `ext/search`, `ext/s3`) — RESP3, MongoDB `OP_MSG`/BSON, Cassandra CQL, ClickHouse, DynamoDB, InfluxDB, Qdrant vectors, Elasticsearch/OpenSearch, and S3/R2/MinIO — with unified CEL filtering.
- **[[Messaging & Event Streaming|Ext-Messaging-and-Streaming]]** (`ext/kafka`, `ext/nats`, `ext/amqp`) — Multi-broker Kafka (SASL, gzip/snappy/lz4/zstd, consumer groups, transactions), NATS & JetStream, and AMQP 0-9-1 / RabbitMQ with publisher confirms & CEL filtering.
- **[[Browser Wasm & Web Platform APIs|Ext-Browser-Wasm]]** (`ext/browser`) — Zero-CDN browser Wasm microkernel (`bridge`, `js`, `dom`, `net`, `storage`, `graphics`, `media`, `device`, `pwa`, `sec`, `ux`) and `@wasm(...)` embedding.
- **[[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]]** (`ext/config`, `ext/host`, `ext/cli`, `ext/log`, `ext/otel`, `ext/resilience`) — 12-factor config & `Secret`, monotonic `HostState` & probes, supervised workers & cron, CLI helpers, structured logging, OpenTelemetry & Prometheus, backoff, circuit breakers, and token buckets.
- **[[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]]** (`ext/xml`, `ext/testcontainers`, `ext/bench`, `plates/ffi/*`) — XPath/XQuery/XSLT, Docker/Podman integration tests (15 presets), HTTP/microbenchmarking, and `Only: ffi` native bindings (DuckDB, LMDB, RocksDB, ODBC, Oracle, Kerberos, OS Keychain, WebView, Tray, Dialog, Notify, Telemetry).

---

## Architecture & Strict Layering

Terrane mechanically enforces unidirectional layering in CI (`./scripts/check-file-sizes.sh`):

```text
  your_plate/ (.trn.v.md + .trn)
        │
        ├──► plates/ext/*     Opinionated application batteries (37 sub-plates; never imported by std/)
        ├──► plates/ffi/*     Capability-gated native C-ABI / OS bindings (14 modules; requires Only: ffi)
        └──► plates/std/*     Unopinionated primitives & codecs (88 terranes; <= 32 KB Wasm ceiling)
```

### Capability Attenuation Pattern

In `_plate.trn.v.md`, declare only the sub-plates you actually use and attenuate their allowed effects to the minimum needed (for example, pure protocol codecs like `ext/sql/driver`, `ext/cel/*`, `ext/auth/jwt`, `ext/http/middleware`, and `ext/xml/*` run with `allow: alloc` only):

```markdown
## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)
- `ext/auth` (allow: `alloc, rng`)
```

---

## Complete Directory (`37` Extension Sub-Plates + `ffi/`)

| Sub-Plate | Modules | Guide |
| :--- | :--- | :--- |
| `ext/pave` | `app`, `attrs`, `client`, `dev`, `flash`, `forms`, `guard`, `hyper`, `oidc`, `ops`, `page`, `pubsub`, `router`, `static`, `testing` | [[Pave Web Framework|Pave-Web-Framework]] |
| `ext/weir` | `stock`, `graph`, `sim`, `runtime`, `ui`, `cache`, `otel` | [[Weir Stocks & Flows Framework|Weir]] |
| `ext/cache` | `l1`, `backplane`, `hybrid`, `otel`, `redis_l2` | [[Hybrid L1/L2 Cache & Backplane|Ext-Cache]] |
| `ext/http` | `app`, `brotli`, `client`, `h2_client`, `h2_server`, `middleware`, `server`, `stream`, `ws` | [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]] |
| `ext/tls` | `conn`, `https`, `keyschedule`, `verify` | [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]] |
| `ext/grpc` | `client`, `frame`, `server` | [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]] |
| `ext/query` | `plan`, `auth`, `mutate`, `rest_docs` | [[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]] |
| `ext/graphql` | `core`, `sdl`, `playground`, `http` | [[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]] |
| `ext/odata` | `core`, `metadata`, `playground`, `http` | [[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]] |
| `ext/brotli` | `codec`, `dict` | [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]] |
| `ext/auth` | `csrf`, `entra`, `jwt`, `oauth2`, `session` | [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]] |
| `ext/cel` | `eval`, `http`, `sql` | [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]] |
| `ext/rules` | `core`, `ruleset`, `session` | [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]] |
| `ext/sql` | `driver` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/postgres` | `client`, `migrate`, `pool`, `scram`, `wire` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/mysql` | `auth`, `client`, `wire` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/mssql` | `client`, `tds`, `utf16` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/sqlite` | `db`, `migrate`, `pool` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/libsql` | `client`, `hrana` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/storage` | `cache`, `wal_kv` | [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]] |
| `ext/redis` | `client`, `pool`, `resp` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/mongo` | `bson`, `cel`, `client`, `wire` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/cassandra` | `client`, `cql` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/clickhouse` | `client`, `format` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/dynamodb` | `client`, `codec` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/influxdb` | `client`, `line` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/qdrant` | `cel`, `client` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/search` | `cel`, `client` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/s3` | `client`, `xml` | [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/kafka` | `batch`, `client`, `cluster`, `codec`, `sasl`, `wire` | [[Messaging & Event Streaming|Ext-Messaging-and-Streaming]] |
| `ext/nats` | `client`, `proto` | [[Messaging & Event Streaming|Ext-Messaging-and-Streaming]] |
| `ext/amqp` | `client`, `wire` | [[Messaging & Event Streaming|Ext-Messaging-and-Streaming]] |
| `ext/browser` | `bridge`, `device`, `dom`, `graphics`, `js`, `media`, `net`, `pwa`, `sec`, `storage`, `ux` | [[Browser Wasm & Web Platform APIs|Ext-Browser-Wasm]] |
| `ext/config` | `dotenv`, `loader`, `secret` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/host` | `cron`, `lifecycle`, `scope`, `worker` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/cli` | `app` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/log` | `logger`, `record` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/otel` | `context`, `db`, `export`, `http`, `log`, `messaging`, `metrics`, `otlp`, `span` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/resilience` | `backoff`, `breaker` | [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] |
| `ext/xml` | `xquery`, `xslt` | [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ext/testcontainers` | `presets`, `runtime`, `spec` | [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ext/bench` | `http`, `runner`, `stats` | [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ffi/*` | `cabi`, `dialog`, `duckdb`, `keychain`, `krb5`, `lmdb`, `notify`, `odbc`, `oracle`, `rocksdb`, `sqlite`, `telemetry`, `tray`, `webview` | [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]] |

---

**Start Reading:** [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]]
