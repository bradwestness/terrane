# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene) are now shipped.

## Now — Verified Boundary Codegen (`terrane gen` Phase 2 Spokes)

- **Additional `terrane gen` Flavor Spokes (targeting the shipped `cli/gen/ir` + `cli/gen/emit` hub + `std/cel` validation lowering):** Expand the verified hub-and-spoke boundary codegen substrate beyond the shipped SQL (`terrane gen db` + `ext/sql`), OpenAPI 3.x (`terrane gen client --openapi` + `x-kubernetes-validations` CEL lowering), and `ext/cel` query/policy stack:
  - *Protobuf / gRPC Flavor (`terrane gen client --proto`):* `.proto` generator emitting `std/proto` codecs, `buf.validate` CEL rule lowering via `std/cel/ast`, and typed `ext/grpc` client/server stubs.
  - *GraphQL Flavor (`terrane gen client --graphql`):* StrawberryShake-style SDL + `.graphql` operation generator emitting selection-set-exact response structs and typed `ext/http` query/mutation clients.
  - *Event / Payload Schema Flavor (`terrane gen schema`):* JSON Schema / Avro / Protobuf / XSD / WSDL payload & SOAP codecs for `ext/kafka`, `ext/nats`, `std/xml`, and webhooks.

## Next — XML Stack & Messaging/Data Stores

- **XML Serdes, XPath, XQuery & XSLT (`std/xml`, `ext/xml`):** Pure-Terrane, Z3-verified XML document and query/transformation stack — structurally immune to XXE and Billion Laughs entity-expansion attacks (zero external DTD resolution, Z3-checked depth and allocation bounds):
  - *XML 1.0 + Namespaces Codec (`std/xml`):* Streaming/tree parser, strict well-formedness & namespace validation, CDATA/PI/comment handling, and canonical/pretty serializer under `std`'s tight Wasm ceiling.
  - *XPath Selector Engine (`std/xml/xpath`):* Pure Z3-verified XPath 1.0/2.0 expression parser and evaluator (axes, predicates, namespaces, node-sets, core functions, bounded evaluation steps).
  - *XSLT & XQuery Engines (`ext/xml/{xslt,xquery}`):* Higher-level XSLT 1.0/2.0 stylesheet transformer (template matching, `apply-templates`, `for-each`, `choose`/`when`, modes, deterministic XML/HTML/text output) and XQuery 1.0/3.1 FLWOR engine (`for`/`let`/`where`/`order by`/`return`, node constructors, user functions) built over `std/xml`.

## Later — Data Stores, C FFI & 1.0 Launch
- **Apache Kafka Client (`ext/kafka`):** Pure-Terrane, Z3-verified Kafka wire protocol client over `std/net/tcp` + `ext/tls` — starting with Tier 1 (`ApiVersions`, `Metadata`, `ListOffsets`, RecordBatch v2 + CRC32C `Produce`/`Fetch` with `none`/`gzip`/`zstd`), followed by Tier 2 (SASL `PLAIN`/`SCRAM-SHA-256`/`SCRAM-SHA-512`/`OAUTHBEARER`, `poll()`-driven consumer groups with classic `JoinGroup`/`SyncGroup`/`Heartbeat` and KIP-848 `ConsumerGroupHeartbeat`, `OffsetFetch`/`OffsetCommit`), and optional LZ4/Snappy + EOS/transactions later.
- **Pure-Terrane Database & Messaging Clients (`ext/`):** Expand zero-C-dependency, Z3-verified wire clients alongside `ext/postgres`, `ext/sqlite`, `ext/redis`, and `ext/kafka`:
  - *SQL Server / Azure SQL (`ext/mssql`):* Open MS-TDS 8.0 / 7.4 over `ext/tls`, SQL Auth (`LOGIN7`) & Entra ID OAuth (`FedAuth`), UTF-16LE framing, and parameterized `sp_executesql` RPCs.
  - *MySQL / MariaDB / TiDB (`ext/mysql`):* Open MySQL binary TCP protocol with `caching_sha2_password` (`std/crypto/{rsa,sha512}` + `ext/tls`) and binary prepared statements.
  - *MongoDB (`ext/mongo`):* Open `OP_MSG` + BSON codec with SCRAM-SHA-256, `ext/tls`, and `std/compress/zstd`.
  - *ClickHouse (`ext/clickhouse`) & Cassandra / ScyllaDB (`ext/cassandra`):* ClickHouse HTTP(S) (`RowBinary`/`JSONEachRow` + Zstd, optional native TCP) and CQL Native v4/v5 binary TCP.
  - *NATS (`ext/nats`) & RabbitMQ (`ext/amqp`):* Lightweight NATS + JetStream TCP/TLS client and AMQP 0-9-1 broker client.
  - *HTTP / gRPC-Native Data Stores:* AWS SigV4 signing (`std/crypto/mac`) and thin `ext/http` / `ext/grpc` clients for S3/R2, DynamoDB, Elasticsearch/OpenSearch, Qdrant, InfluxDB, and Turso/libSQL.
- **Capability-Gated C FFI & Native Desktop Integration (`ffi`):** Keep Terrane pure by default for algorithms, formats, and wire protocols, and introduce P/Invoke-style dynamic C FFI (`dlopen`/`LoadLibrary`, zero build-time C compiler required, gated by an explicit `ffi` capability and flagged as an unverified TCB boundary in VerifiedMark) strictly for unavoidable OS and vendor libraries:
  - *Embedded & Enterprise DB FFI:* DuckDB (`libduckdb`), RocksDB/LMDB, Oracle (`ODPI-C`), ODBC (`unixODBC`/`odbc32`), System SQLite (`libsqlite3`), and OS Kerberos/GSSAPI/SSPI (unlocking Active Directory / Windows Integrated Auth for `ext/mssql`, `ext/kafka`, and `ext/postgres`).
  - *Native Desktop & OS Services (`ext/desktop`):* System WebView (`WebView2` / `WKWebView` / `WebKitGTK` for tiny native Pave desktop shells), system tray / menu bar (`Shell_NotifyIconW` / `NSStatusBar` / `StatusNotifierItem`), native file/alert dialogs, OS notifications, and OS keychains (`DPAPI` / macOS Keychain / `libsecret`).
  - *Cross-Platform Host Telemetry Tray Sample (`examples/`):* One cross-compiled Linux/macOS/Windows menu-bar/systray monitor exercising native CPU/GPU/thermal telemetry FFI, pure Z3-verified Terrane SVG sparkline & area graphs in a native Pave WebView popup, threshold OS notifications with hysteresis/cooldown, native Save dialogs for SVG/CSV/DB snapshots, and OS Keychain storage for optional alert webhooks.
- **External Web Benchmark Submissions (`HttpArena` & `the-benchmarker/web-frameworks`):** Post-1.0 (after Phase 5 hardening), publish versioned GHCR toolchain images and submit reproducible, pinned Docker entries to `http-arena/HttpArena` (HTTP/1.1, JSON, compression, upload, DB, and mixed profiles) and `the-benchmarker/web-frameworks` (v2 contract).
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, unsigned integer types, debugger/profiler/coverage tooling, and a package registry.
