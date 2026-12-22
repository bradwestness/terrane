# Roadmap — Path to 1.0

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

The goal for **Terrane 1.0** is a production-ready, zero-dependency general-purpose systems & web language capable of running real long-lived services end-to-end with verified memory safety, native TLS 1.3, modern RPC/web protocols, external database drivers, and production crash/telemetry visibility.

## Now — 1.0 Modern Protocols, Data & App Ecosystem

1. **Full HTTP/2 Support (`std/http/h2` + `ext/http`):** Z3-verified RFC 9113 binary framing (`DATA`, `HEADERS`, `RST_STREAM`, `SETTINGS`, `PING`, `GOAWAY`, `WINDOW_UPDATE`, `CONTINUATION`), RFC 7541 HPACK header compression (static + bounded dynamic table + Huffman codec), per-stream and connection-level flow control, trailers, and concurrent stream multiplexing over both cleartext `h2c` (prior knowledge / upgrade) and TLS ALPN `"h2"` across `ext/http/server` (`ConnPool` / `io_uring` / `epoll` / `kqueue`) and `ext/http/client` with automatic HTTP/1.1 fallback.
2. **Full gRPC & Protocol Buffers Support (`std/proto` + `ext/grpc` + compile-time service wiring):** Zero-dependency, Z3-verified Protobuf v3 wire codec (`plates/std/proto/`: varints, zigzag, packed repeated fields, length-delimited submessages, bounded nesting, unknown-field preservation); full gRPC-over-HTTP/2 transport (`plates/ext/grpc/`: length-prefixed framing with `gzip`/`zstd` compression, `grpc-status`/`grpc-message` trailers, `grpc-timeout` deadlines, metadata + `ext/otel` `traceparent` propagation, unary + server/client/bidirectional streaming, gRPC Health Checking, and Server Reflection); and compile-time `.proto` / `## Grpc` stub and dispatcher synthesis with capability attenuation.
3. **Streaming Web Protocols, Large Payloads & Runtime Static Assets (`ext/http` + `ext/pave`):** Server-Sent Events (SSE) with Pave/HTMX ergonomics, full-duplex WebSockets (RFC 6455 over `ws://` and `wss://`), streaming request/response bodies without full-payload RAM buffering, `multipart/form-data` upload parsing, and capability-confined runtime disk/CDN static asset serving (`ext/pave/static` + `## Assets` `(disk)`/`(external)` modes with Z3-proved path traversal rejection, `ETag`/`304`, and `206 Partial Content` byte-range streaming for large/mutable media).

## Next — 1.0 Persistence, Ergonomics & Package Lockfiles

4. **Networked Database & Cache Drivers (`ext/postgres`, `ext/redis`, `ext/sqlite` migrations):**
   - `plates/ext/postgres/`: Native PostgreSQL v3 wire protocol over TCP/TLS (`SCRAM-SHA-256`, parameterized extended queries, transactions, connection pooling, schema migrations).
   - `plates/ext/redis/`: Native RESP3 client over TCP/TLS (commands, pipelining, pub/sub, connection pooling for distributed sessions, caches, and rate limiting).
   - `plates/ext/sqlite/`: Built-in schema migration runner, WAL + `busy_timeout` defaults, and read-pool/single-writer helpers for single-node production apps.
5. **DateTime, Linear-Time Regex & Background Worker Supervision:**
   - `std/time`: RFC 3339 / ISO-8601 parsing & formatting, calendar arithmetic, and UTC/IANA offset handling.
   - `std/text`: Z3-bounded linear-time NFA regex engine (`ReDoS`-impossible by construction) and URL/query/form codecs.
   - `ext/host`: In-process supervised background workers, periodic cron/interval jobs, structured cancellation tokens, and bounded concurrency with graceful `SIGTERM` drain.
6. **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later — Post-1.0 Ergonomics, Tooling & Performance

- **Library Language Ergonomics:** Lightweight typed function pointers / callbacks (eliminating switch-table boilerplate for middleware, gRPC interceptors, and DB transactions) and full native `f64` math + fixed-point `Decimal` types for finance/analytics.
- **IDE & Human Review Tooling (`terrane lsp`):** Thin Language Server Protocol frontend over the compiler oracle providing live diagnostics, VerifiedMark contract hover, and go-to-definition for `.trn.v.md`, `.trn`, and Pave `views/*.html`.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
