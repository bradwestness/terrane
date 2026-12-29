# Extensions (`plates/ext/` & `plates/ffi/`)

**`plates/ext/`** is Terrane's first-party, Z3-verified extensions library (**47** sub-plates) covering HTTP/TLS/gRPC, GraphQL/OData, Auth/CEL/Rules, SQL & NoSQL databases, Hybrid Caching, Durable Job Queues, Decision Models, Messaging & Event Streaming, Browser WebAssembly, **Slipform** Static Site Generation (`ext/slipform`), Pure-Terrane Image & WebP Processing (`ext/image`), Host/Config/Observability, XML, Testcontainers, and the Pave & Weir frameworks — complemented by **`plates/ffi/`** (**2** cross-platform app shells — `ffi/pave_desktop`, `ffi/pave_mobile` — plus capability-gated native C-ABI / OS bindings).

Every extension is **100% self-hosted in Terrane** with zero ambient authority: you only grant (and only link) the exact capabilities your Plate declares in `_plate.trn.v.md`. All **49** first-party `ext/*` + `ffi/*` Plates are published out-of-band to GHCR and can be checked, updated, and OSV-audited anytime via `terrane outdated`, `terrane update`, and `terrane audit`.

> **Spec-first workflow:** Humans declare `## Permissions`, `## Dependencies`, and declarative sections in `.trn.v.md`. Your AI agent queries these libraries directly via [[MCP Compiler Oracle|MCP-Oracle]] (`terrane_std_catalog`) and synthesizes `.trn/` behind the scenes.

---

## Topic Guides

- **[[Pave Framework|Pave-Web-Framework]]** (`ext/pave`, `ffi/pave_desktop`, `ffi/pave_mobile`) — Full-stack Web (compile-time views, ~27 KB Wasm HATEOAS, Light-DOM `<pave-*>` components, OIDC, SSE/WS PubSub, pluggable storage/backplanes), Desktop (OS WebViews + D-Bus SNI tray), and Mobile (Android APK + iOS `XCFramework`).
- **[[Weir Event-Processing Framework|Weir]]** (`ext/weir` + `terrane gen weir`) — Multi-source / multi-sink `WeirHost` & `WeirHttpHost` runtime with per-worker fault isolation, deterministic `ext/rules`, probabilistic `ext/decision` valves, multi-pod caching, burst simulation, and `/simulate` Control-Plane UI.
- **[[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]]** (`ext/http`, `ext/tls`, `ext/grpc`, `ext/brotli`) — Zero-alloc multi-core `ext/http/app`, HTTP/1.1 + HTTP/2 client & server, SSE/multipart, WebSockets, pure-Terrane TLS 1.3 & mTLS, gRPC + `## Grpc`, and opt-in Brotli.
- **[[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]]** (`ext/query`, `ext/graphql`, `ext/odata`) — Unified `QueryPlan + CEL1` zero-over-fetching SQL/JSON compiler, GraphQL SDL + mutations + gated introspection, OData v4 `$filter` -> `CEL1` + CSDL `$metadata`, `## GraphQL` / `## OData` codegen, `.http` companions, and zero-CDN Playgrounds.
- **[[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]]** (`ext/auth`, `ext/cel`, `ext/rules`) — JWT/JWS/JWKS (`HS256`/`EdDSA`/`ES256`/`RS256`), AEAD cookie sessions, CSRF, OAuth 2.0 PKCE + OIDC, Azure Entra WLI/Managed Identity, CEL evaluation/HTTP/SQL pushdown, and Z3-verifiable production rules.
- **[[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]]** (`ext/sql`, `ext/postgres`, `ext/mysql`, `ext/mssql`, `ext/sqlite`, `ext/libsql`, `ext/storage`) — Unified TLV parameters, PostgreSQL v3, MySQL 8, SQL Server TDS 8.0 / `FEDAUTH`, embedded AOT SQLite 3.55.0, libSQL/Turso, TTL cache, and CRC-32C WAL KV.
- **[[Hybrid L1/L2 Cache & Backplane|Ext-Cache]]** (`ext/cache`) — Z3-verified L1 LRU + Fail-Safe cache, cross-pod backplane (`SET`/`REMOVE`/`EXPIRE`/`CLEAR_TAG`) with loop suppression, L2 circuit breaker, and Redis L2 adapter.
- **[[Durable Job Queues & Outbox|Ext-Jobs]]** (`ext/jobs`) — Crash-safe SQLite and PostgreSQL (`FOR UPDATE SKIP LOCKED`) durable background job queues, lease recovery, and transactional outbox relays.
- **[[Probabilistic Decision Models|Ext-Decision]]** (`ext/decision`) — Vendor-agnostic fixed-point (`0..=10000` bps) classification/triage gates for calibrated HTTP / ONNX / OpenAI-compatible logprobs scorers with Z3 abstention & fallback proofs.
- **[[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]]** (`ext/redis`, `ext/mongo`, `ext/cassandra`, `ext/clickhouse`, `ext/dynamodb`, `ext/influxdb`, `ext/qdrant`, `ext/search`, `ext/s3`) — RESP3, MongoDB BSON, Cassandra CQL, ClickHouse, DynamoDB, InfluxDB, Qdrant vectors, Elasticsearch/OpenSearch, and S3/R2/MinIO with unified CEL filtering.
- **[[Messaging & Event Streaming|Ext-Messaging-and-Streaming]]** (`ext/kafka`, `ext/nats`, `ext/amqp`) & **[[Azure Service Bus|Ext-ServiceBus]]** (`ext/servicebus`) — Multi-broker Kafka, NATS/JetStream, AMQP 0-9-1, and OASIS AMQP 1.0 Service Bus (queues, topics, subscriptions, session mode).
- **[[Browser Wasm & Web Platform APIs|Ext-Browser-Wasm]]** (`ext/browser`) — Zero-CDN browser Wasm microkernel (`bridge`, `js`, `dom`, `net`, `storage`, `graphics`, `media`, `device`, `pwa`, `sec`, `ux`) and `@wasm(...)` embedding.
- **[[Slipform Static Site Generator|Slipform]]** (`ext/slipform`, `ext/image`) — Pure-Terrane CommonMark/GFM Markdown compiler, YAML/TOML frontmatter, build-time syntax highlighter, collapsible sidebar/TOC/search-index JSON, `sitemap.xml` builder, and pure-Terrane PNG/JPEG decoding, proportional resizing, and RFC 6386 VP8/VP8L WebP encoding (`Only: alloc`, zero FFI) pairing with **[[Tarmac|Pave-Views-and-Templates]]** `views/*.trn.*` templates.
- **[[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]]** (`ext/config`, `ext/host`, `ext/cli`, `ext/log`, `ext/otel`, `ext/resilience`) — 12-factor config & `Secret`, monotonic `HostState` & probes, supervised workers & cron, CLI helpers, structured logging, OpenTelemetry & Prometheus, backoff, and circuit breakers.
- **[[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]]** (`ext/xml`, `ext/testcontainers`, `ext/bench`, `plates/ffi/*`) — XPath/XQuery/XSLT, Docker/Podman integration tests, HTTP/microbenchmarking, and `Only: ffi` native bindings.

---

## Capability Attenuation Pattern

In `_plate.trn.v.md`, declare only the sub-plates you use and attenuate their allowed capabilities to the minimum required (pure codecs such as `ext/sql/driver`, `ext/cel/*`, `ext/query/*`, and `ext/http/middleware` run under `allow: alloc` only):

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

## Complete Directory (`47` `ext/*` + `2` `ffi/*` Sub-Plates)

| Sub-Plate | Modules | Guide |
| :--- | :--- | :--- |
| `ext/pave` | `app`, `attrs`, `client`, `components`, `dev`, `flash`, `forms`, `guard`, `hyper`, `oidc`, `ops`, `page`, `pubsub`, `pubsub_backplane`, `router`, `static`, `storage`, `testing`, `webview` | [[Pave Framework\|Pave-Web-Framework]] |
| `ext/slipform` | `blog`, `highlight`, `markdown`, `site_index` | [[Slipform Static Site Generator\|Slipform]] |
| `ext/image` | `core`, `png`, `jpeg`, `webp` | [[Slipform Static Site Generator\|Slipform]] |
| `ext/weir` | `cache`, `conn_amqp`, `conn_http`, `conn_jobs`, `conn_kafka`, `conn_nats`, `conn_pg_jobs`, `conn_servicebus`, `envelope`, `graph`, `host`, `http_host`, `otel`, `runtime`, `sim`, `stock`, `ui`, `valve_decision` | [[Weir Event-Processing Framework\|Weir]] |
| `ext/http` | `app`, `brotli`, `client`, `h2_client`, `h2_server`, `middleware`, `server`, `stream`, `ws` | [[HTTP, TLS 1.3, gRPC & Compression\|Ext-HTTP-TLS-and-gRPC]] |
| `ext/tls` | `conn`, `https`, `keyschedule`, `verify` | [[HTTP, TLS 1.3, gRPC & Compression\|Ext-HTTP-TLS-and-gRPC]] |
| `ext/grpc` | `client`, `frame`, `server` | [[HTTP, TLS 1.3, gRPC & Compression\|Ext-HTTP-TLS-and-gRPC]] |
| `ext/brotli` | `codec`, `dict` | [[HTTP, TLS 1.3, gRPC & Compression\|Ext-HTTP-TLS-and-gRPC]] |
| `ext/query` | `auth`, `mutate`, `plan`, `rest_docs` | [[GraphQL, OData v4 & Query Pushdown\|Ext-GraphQL-OData-and-API-Query]] |
| `ext/graphql` | `core`, `http`, `playground`, `sdl` | [[GraphQL, OData v4 & Query Pushdown\|Ext-GraphQL-OData-and-API-Query]] |
| `ext/odata` | `core`, `http`, `metadata`, `playground` | [[GraphQL, OData v4 & Query Pushdown\|Ext-GraphQL-OData-and-API-Query]] |
| `ext/auth` | `csrf`, `entra`, `jwt`, `oauth2`, `session` | [[Auth, Identity & CEL Policies\|Ext-Auth-and-CEL]] |
| `ext/cel` | `eval`, `http`, `sql` | [[Auth, Identity & CEL Policies\|Ext-Auth-and-CEL]] |
| `ext/rules` | `core`, `ruleset`, `session` | [[Auth, Identity & CEL Policies\|Ext-Auth-and-CEL]] |
| `ext/decision` | `core`, `providers` | [[Probabilistic Decision Models\|Ext-Decision]] |
| `ext/cache` | `backplane`, `hybrid`, `l1`, `otel`, `redis_l2` | [[Hybrid L1/L2 Cache & Backplane\|Ext-Cache]] |
| `ext/jobs` | `core`, `otel`, `pg_store`, `runner`, `sql_codec`, `sqlite_store` | [[Durable Job Queues & Outbox\|Ext-Jobs]] |
| `ext/sql` | `driver` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/postgres` | `client`, `migrate`, `pool`, `scram`, `wire` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/mysql` | `auth`, `client`, `wire` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/mssql` | `client`, `tds`, `utf16` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/sqlite` | `db`, `migrate`, `pool` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/libsql` | `client`, `hrana` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/storage` | `cache`, `wal_kv` | [[SQL Databases & Local Storage\|Ext-Relational-Databases-and-Storage]] |
| `ext/redis` | `client`, `pool`, `resp` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/mongo` | `bson`, `cel`, `client`, `wire` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/cassandra` | `client`, `cql` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/clickhouse` | `client`, `format` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/dynamodb` | `client`, `codec` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/influxdb` | `client`, `line` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/qdrant` | `cel`, `client` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/search` | `cel`, `client` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/s3` | `client`, `xml` | [[NoSQL, Analytics, Search & S3\|Ext-NoSQL-Analytics-Search-and-S3]] |
| `ext/kafka` | `batch`, `client`, `cluster`, `codec`, `sasl`, `wire` | [[Messaging & Event Streaming\|Ext-Messaging-and-Streaming]] |
| `ext/nats` | `client`, `proto` | [[Messaging & Event Streaming\|Ext-Messaging-and-Streaming]] |
| `ext/amqp` | `client`, `wire` | [[Messaging & Event Streaming\|Ext-Messaging-and-Streaming]] |
| `ext/servicebus` | `amqp1_codec`, `auth`, `client`, `session`, `wire`, `wire_session` | [[Azure Service Bus\|Ext-ServiceBus]] |
| `ext/browser` | `bridge`, `device`, `dom`, `graphics`, `js`, `media`, `net`, `pwa`, `sec`, `storage`, `ux` | [[Browser Wasm & Web Platform APIs\|Ext-Browser-Wasm]] |
| `ext/config` | `dotenv`, `loader`, `secret` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/host` | `cron`, `lifecycle`, `scope`, `worker` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/cli` | `app` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/log` | `logger`, `record` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/otel` | `context`, `db`, `export`, `http`, `log`, `messaging`, `metrics`, `otlp`, `span` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/resilience` | `backoff`, `breaker` | [[Host, Config, CLI & Observability\|Ext-Host-Config-CLI-and-Observability]] |
| `ext/xml` | `xquery`, `xslt` | [[XML, Testcontainers, Bench & FFI\|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ext/testcontainers` | `presets`, `runtime`, `spec` | [[XML, Testcontainers, Bench & FFI\|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ext/bench` | `http`, `runner`, `stats` | [[XML, Testcontainers, Bench & FFI\|Ext-XML-Testcontainers-Bench-and-FFI]] |
| `ffi/pave_desktop` | `app` (plus low-level `ffi/{dbus_wire,dialog,keychain,notify,sni_wire,telemetry,tray,webview}`) | [[Pave Desktop & Mobile\|Pave-Desktop]] |
| `ffi/pave_mobile` | `app`, `device`, `media`, `sensors`, `storage` | [[Pave Desktop & Mobile\|Pave-Desktop]] |
| `ffi/*` (data/sys) | `cabi`, `duckdb`, `krb5`, `lmdb`, `odbc`, `oracle`, `rocksdb`, `sqlite` | [[XML, Testcontainers, Bench & FFI\|Ext-XML-Testcontainers-Bench-and-FFI]] |
