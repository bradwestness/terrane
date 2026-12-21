# Roadmap — Path to 1.0

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

The goal for **Terrane 1.0** is a production-ready, zero-dependency general-purpose systems & web language capable of running real long-lived services end-to-end with verified memory safety, native TLS 1.3, modern RPC/web protocols, external database drivers, and production crash/telemetry visibility.

## Now — 1.0 Production Runtime & Security Foundations

1. **Nested Struct Invariant Propagation (`spec_verify`):** Automatically expand imported `## Invariants` for struct-typed fields nested inside wrapper structs so wrapper state types do not need separate parameter passing to satisfy callee preconditions.
2. **Long-Lived Heap Reclamation (`std/alloc` Slab/Region Allocator):** Pair zero-cost lexical `(arena_scope ...)` request scratch with a reclaimable size-class heap / region allocator (`mmap`/`munmap` + free lists + explicit `free`/`drop`) so long-lived dynamic collections (`Vec`, `StrMap`, caches, HTTP/2 stream tables, WebSocket registries) recycle memory without monotonic arena growth.
3. **Monotonic Clock, Socket Deadlines & Crash Diagnostics:**
   - Add `clock.mono_ns` (`CLOCK_MONOTONIC` / `mach_absolute_time` / `QueryPerformanceCounter`) so timeouts, circuit breakers, rate limiters, and `elapsed_*` are immune to wall-clock NTP jumps.
   - Add per-operation connect/read/write deadlines to outbound `std/net/tcp`, `std/net/dns`, and `std/http/client` so stalled upstreams cannot hang worker threads.
   - Emit compact `.rodata` symbol/trap tables for human-readable native panic/trap backtraces on `stderr`, wire DWARF `-g` symbols through `--target llvm`, and expose `sys.mem_stats` (arena/heap usage, peak RSS, open FDs) to `ext/otel/metrics`.
4. **Production Cryptography & Auth Primitives (`std/crypto` + `ext/auth`):**
   - `plates/std/crypto/`: CSPRNG byte generation (`fill_bytes`, UUIDv4/ULID, URL-safe tokens), HMAC-SHA256, HKDF, AEAD (`ChaCha20-Poly1305` / `AES-256-GCM`), Ed25519 / ECDSA P-256 / RSA-SHA256 verification, and password hashing (`Argon2id` / `PBKDF2-SHA256`).
   - `plates/ext/auth/`: JWT/JWS/JWKS verification, signed/encrypted cookie sessions, CSRF protection, and OAuth2/OIDC client helpers.
5. **Native TLS 1.3 (Client & Server, ALPN, mTLS) & Dual-Stack IPv6 (`std/net` + `std/http`):**
   - Replace the `curl` subprocess shim in `http.tls_fetch` with a stream-level native TLS 1.3 transport (`tls_connect`, `tls_accept`, `tls_read`, `tls_write`, ALPN `"h2"` / `"http/1.1"`, OS root store + custom CA/mTLS certs) enabling persistent HTTPS connection pooling, native HTTPS/gRPC termination, and TLS database connections.
   - Extend `std/net` (`tcp_listen`, `tcp_connect`, `dns`) to dual-stack IPv6 (`AF_INET6`) and `AAAA` DNS records.

## Next — 1.0 Modern Protocols, Data & App Ecosystem

6. **Full HTTP/2 Support (`std/http/h2` + `ext/http`):** Z3-verified RFC 9113 binary framing (`DATA`, `HEADERS`, `RST_STREAM`, `SETTINGS`, `PING`, `GOAWAY`, `WINDOW_UPDATE`, `CONTINUATION`), RFC 7541 HPACK header compression (static + bounded dynamic table + Huffman codec), per-stream and connection-level flow control, trailers, and concurrent stream multiplexing over both cleartext `h2c` (prior knowledge / upgrade) and TLS ALPN `"h2"` across `ext/http/server` (`ConnPool` / `io_uring` / `epoll` / `kqueue`) and `ext/http/client` with automatic HTTP/1.1 fallback.
7. **Full gRPC & Protocol Buffers Support (`std/proto` + `ext/grpc` + compile-time service wiring):** Zero-dependency, Z3-verified Protobuf v3 wire codec (`plates/std/proto/`: varints, zigzag, packed repeated fields, length-delimited submessages, bounded nesting, unknown-field preservation); full gRPC-over-HTTP/2 transport (`plates/ext/grpc/`: length-prefixed framing with `gzip`/`zstd` compression, `grpc-status`/`grpc-message` trailers, `grpc-timeout` deadlines, metadata + `ext/otel` `traceparent` propagation, unary + server/client/bidirectional streaming, gRPC Health Checking, and Server Reflection); and compile-time `.proto` / `## Grpc` stub and dispatcher synthesis with capability attenuation.
8. **Streaming Web Protocols & Large Payloads (`ext/http` + `ext/pave`):** Server-Sent Events (SSE) with Pave/HTMX ergonomics, full-duplex WebSockets (RFC 6455 over `ws://` and `wss://`), streaming request/response bodies without full-payload RAM buffering, and `multipart/form-data` upload parsing.
9. **Networked Database & Cache Drivers (`ext/postgres`, `ext/redis`, `ext/sqlite` migrations):**
   - `plates/ext/postgres/`: Native PostgreSQL v3 wire protocol over TCP/TLS (`SCRAM-SHA-256`, parameterized extended queries, transactions, connection pooling, schema migrations).
   - `plates/ext/redis/`: Native RESP3 client over TCP/TLS (commands, pipelining, pub/sub, connection pooling for distributed sessions, caches, and rate limiting).
   - `plates/ext/sqlite/`: Built-in schema migration runner, WAL + `busy_timeout` defaults, and read-pool/single-writer helpers for single-node production apps.
10. **DateTime, Linear-Time Regex & Background Worker Supervision:**
    - `std/time`: RFC 3339 / ISO-8601 parsing & formatting, calendar arithmetic, and UTC/IANA offset handling.
    - `std/text`: Z3-bounded linear-time NFA regex engine (`ReDoS`-impossible by construction) and URL/query/form codecs.
    - `ext/host`: In-process supervised background workers, periodic cron/interval jobs, structured cancellation tokens, and bounded concurrency with graceful `SIGTERM` drain.
11. **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later — Post-1.0 Ergonomics, Tooling & Performance

- **Library Language Ergonomics:** Lightweight typed function pointers / callbacks (eliminating switch-table boilerplate for middleware, gRPC interceptors, and DB transactions) and full native `f64` math + fixed-point `Decimal` types for finance/analytics.
- **IDE & Human Review Tooling (`terrane lsp`):** Thin Language Server Protocol frontend over the compiler oracle providing live diagnostics, VerifiedMark contract hover, and go-to-definition for `.trn.v.md`, `.trn`, and Pave `views/*.html`.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
