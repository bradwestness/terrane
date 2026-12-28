# Building Real-World Apps (`plates/ext/` & Polyglot Wasm)

Once you have the basics from [[Getting Started|Getting-Started]], Terrane gives you a first-party, Z3-verified extensions library (**`plates/ext/`**) plus a **zero-import Polyglot Wasm** integration path for building production-style CLIs, APIs, and web applications.

> **Spec-first workflow:** Humans author `_plate.trn.v.md` and `<module>.trn.v.md` boundaries (`## Permissions`, `## Dependencies`, `## Config`, `## Services`, `## Routes`, `## Grpc`, `## Wasm`, `## Behavior`); AI agents query `terrane_std_catalog` (`scope: "all"`) via [[MCP Compiler Oracle|MCP-Oracle]] to inspect library signatures plus embedded `## Guidance` steering and synthesize `.trn/`. Any `.trn` snippets below are collapsed inside **Under the hood** blocks.

---

## 1. `std/` vs. `ext/` Layering

Terrane keeps a strict, CI-enforced boundary between its standard library and its opinionated application libraries:

- **`plates/std/`** (88 terranes across 21 sub-plates, tight `<= 32 KB` Wasm ceiling): unopinionated primitives, codecs (`json`, `toml`, `proto`, `compress`, `html`, `crypto`, `xml`, `cel`), OS/DST capability wrappers (`io`, `fs`, `net`, `http`, `time`, `rand`, `proc`, `async`, `sim`). Never depends on `ext/`.
- **`plates/ext/`** (36 first-party sub-plates, 129 terranes) & **`plates/ffi/`** (14 capability-gated C-ABI/OS bindings): ergonomic "90% case" application building blocks built strictly on `std/` — never adding ambient authority or hidden runtimes. See the complete [[Extensions (`plates/ext/` & `ffi/`)|Extensions]] topic guide series for runnable consumer usage examples across every library.

| Extension Plate | Capabilities | What It Gives You |
| :--- | :--- | :--- |
| `ext/pave` | `alloc, io, clock, fs, net, dom, rng` | **Pave** HATEOAS web framework (`views/*.{html,xml,svg}` with `@extends`/`@slot`/`@include`/`@each`, `## Assets`, typed routing & RFC 9457 errors, forms/multipart/flash, auth/CSRF/CSP/CEL guards, SSE/WS PubSub, `/healthz`/`/readyz`/`/metrics`, zero-socket `ext/pave/testing`, and zero-CDN Wasm HATEOAS client). See [[Pave Web Framework|Pave-Web-Framework]]. |
| `ext/browser` | `alloc` | Zero-dependency browser WebAssembly & `dom` capability bridge (`TerraneWasm.load`) supporting both stateless `Only: alloc` modules and stateful `Only: alloc, dom` browser apps with `__indirect_function_table` closure callbacks and explicit capability-scoped JS interop (`opts.js`). |
| `ext/tls` | `alloc, clock, fs, net, rng` | Pure-Terrane RFC 8446 **TLS 1.3** client & server transport (`tls_connect`, `tls_accept`, ALPN `"h2"`/`"http/1.1"`, mutual TLS, OS root CA & custom CA verification) and persistent HTTPS/1.1 keep-alive pooling (`https_connect`/`https_fetch`) with zero OpenSSL/curl dependencies. |
| `ext/http` | `alloc, clock, rng, fs, http, net` | Pluggable HTTP middleware (negotiated `zstd`/`gzip`/`deflate` compression, security headers, CORS, Bearer auth, access logs), ergonomic JSON/REST client over native TLS 1.3 with automatic HTTP/2 ALPN `"h2"` + HTTP/1.1 fallback & mTLS, full RFC 9113 HTTP/2 client & server (`h2_client`, `h2_server`), streaming HTTP/1.1 bodies, Server-Sent Events (SSE), RFC 7578 `multipart/form-data` (`stream`), full-duplex RFC 6455 WebSockets over `ws://` & TLS 1.3 `wss://` (`ws`), and multi-worker HTTP/1.1 server (with opt-in Linux `io_uring`). |
| `ext/grpc` | `alloc, clock, fs, net, rng` | Full **gRPC-over-HTTP/2** client & server (`h2c` & TLS 1.3 ALPN `"h2"`): `identity`/`gzip`/`zstd` length-prefixed framing, `grpc-timeout` deadlines, W3C `traceparent` metadata, unary + server/client/bidirectional streaming, concurrent multiplexing, Trailers-Only errors, and built-in Health Checking & Server Reflection. |
| `ext/query`, `ext/graphql`, `ext/odata` | `alloc` | First-class **GraphQL**, **OData v4**, and unified **`QueryPlan + CEL1`** zero-over-fetching SQL/JSON pushdown (column allowlists with zero `SELECT *`, N+1-free batched `IN (...)`, GraphQL SDL + depth/complexity caps + gated introspection, OData v4 `$filter` -> `CEL1` + CSDL `$metadata`, `.http` companions, and fail-closed env-gated Playgrounds). See [[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]]. |
| `ext/auth` | `alloc, clock, rng, fs, http, net` | Production authentication: JWT/JWS/JWKS verification (`HS256`, `EdDSA`, `ES256`, `RS256`), HKDF + ChaCha20-Poly1305 encrypted cookie sessions with key rotation, HMAC-SHA256 CSRF protection, and OAuth2/OIDC PKCE client helpers. |
| `ext/config` | `alloc, fs, io` | Layered 12-factor config (`defaults < config.toml < .env < ENV < *_FILE / $CREDENTIALS_DIRECTORY < CLI`), fail-fast validation, and opaque `Secret` type (always renders `[REDACTED]`, constant-time compare, explicit zeroize). |
| `ext/host` | `alloc, async, clock, fs, http, io, net, rng` | Z3-verified application lifecycle state machine (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`), graceful drain, `/healthz` & `/readyz` probes, and per-request `RequestScope`. |
| `ext/sqlite` | `alloc, io, fs` | Embedded **SQLite 3.55.0** backed by AOT-compiled `sqlite3.wasm` — parameterized queries, typed rows, JSON output, and capability-sandboxed file persistence with zero `.so`/`.dll` deps. |
| `ext/storage` | `alloc, clock, fs` | Durable TTL key-value cache with stale-on-error fallback (`cache`) and crash-safe CRC-32C 4 KB-aligned append-only WAL KV store with torn-tail recovery (`wal_kv`). |
| `ext/log` | `alloc, clock, io` | Structured JSON and leveled logging with pluggable sinks and trace correlation. |
| `ext/otel` | `alloc, async, clock, fs, http, io, net, rng` | Capability-tiered **OpenTelemetry**: W3C `traceparent`/`Server-Timing`, nanosecond spans, atomic Prometheus `/metrics`, OTLP/HTTP JSON (`v1/traces`, `v1/metrics`, `v1/logs`), and HTTP/Pave/SQLite instrumentation. |
| `ext/resilience` | `alloc, clock, rng` | Full-jitter exponential backoff, RFC 9110 `Retry-After` parsing, Z3-proved 3-state Circuit Breaker (`CLOSED`/`OPEN`/`HALF_OPEN`), and millitoken Token-Bucket Rate Limiter. |
| `ext/cli` | `alloc, io` | Opinionated CLI app runner helpers (`--help`/`--version`/unknown-flag handling, port parsing, styled errors). |
| `ext/brotli` | `alloc` | Opt-in RFC 7932 Brotli (`Content-Encoding: br`) codec with its 122 KB static dictionary (zero bytes paid if unused). |
| `ext/bench` | `alloc, async, clock, fs, io, net` | 64-bucket latency histogram (`p50`/`p95`/`p99`), microbenchmark runner, and multi-threaded HTTP/1.1 keep-alive/pipelining load generator. |

---

## 2. Declarative App Specs: `## Config`, `## Services`, and `## Routes`

Terrane lets humans declare application wiring right in `_plate.trn.v.md` and `main.trn.v.md`, so the compiler verifies and synthesizes boilerplate safely:

### Typed Configuration (`## Config`)

Declare typed settings, defaults, and secret flags in your spec; `ext/config` loads them in 12-factor precedence (`defaults < config.toml < .env < ENV < *_FILE < CLI`) and prevents secrets from leaking into logs or plaintext TOML:

```markdown
## Config
- `PORT`: `int` (default: `8080`, range: `1..65535`)
- `DB_PATH`: `string` (default: `notes.db`)
- `API_TOKEN`: `secret` (optional)
```

### Lifecycle & Scoped Services (`## Services`)

Declare singletons and per-request scoped dependencies in `_plate.trn.v.md`. `ext/host` drives startup, readiness probes (`/healthz`, `/readyz`), OS signal handling (`SIGINT`/`SIGTERM`), and graceful shutdown in a Z3-verified monotonic state machine:

```markdown
## Services
- `db`: singleton `ext/sqlite/db::SqliteDb`
- `req`: scoped `ext/host/scope::RequestScope`
```

### Declarative HTTP & OpenAPI 3.1 (`## Routes`)

Declare REST routes in `main.trn.v.md` to get automatic route dispatch and one-command OpenAPI 3.1 + JSON Schema generation:

```bash
terrane openapi examples/notes -o notes-openapi.json
```

### Compile-Time Protobuf & gRPC Services (`## Grpc`)

Declare `.proto` files and optional handler bindings in `_plate.trn.v.md` to synthesize verified Protobuf v3 codecs (`<plate>/grpc`, attenuated to `Only: alloc` when `ext/grpc` is not in `## Dependencies`) and a cycle-free `<plate>/grpc_server::grpc_dispatch` dispatcher with built-in Health Checking and Server Reflection:

```markdown
## Grpc
- `proto/greeter.proto`
- `greeter.Greeter/SayHello` -> `handlers::say_hello`
```

Handler modules (`handlers.trn`) import `<plate>/grpc` for typed request/response structs and can remain strictly `Only: alloc`.

See [`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes) for a complete dual-mode app combining CLI subcommands, a Pave WebAssembly HATEOAS web UI, a JSON REST API, embedded SQLite 3.55.0, `## Config`, `## Services`, and `## Routes`.

---

## 3. Persistence: PostgreSQL, Redis, SQLite & Crash-Safe Storage

### Native PostgreSQL v3 Driver (`ext/postgres`)

Add `- ext/postgres (allow: alloc, clock, fs, net, rng)` to `## Dependencies`. Speaks the PostgreSQL v3.0 wire protocol directly over dual-stack TCP or pure-Terrane TLS 1.3 (`SSLRequest` STARTTLS via `ext/tls`) with RFC 7677 `SCRAM-SHA-256` authentication, pipelined parameterized Extended Queries (`Parse`/`Bind`/`Describe`/`Execute`/`Sync`), closure-driven atomic transactions (`pg_with_tx`), SHA-256 checksum-verified schema migrations (`ext/postgres/migrate`), and bounded connection pooling (`ext/postgres/pool`).

### Native Redis RESP3 Driver (`ext/redis`)

Add `- ext/redis (allow: alloc, clock, fs, net, rng)` to `## Dependencies`. Speaks RESP3 (with RESP2 fallback) over TCP or TLS 1.3 (`rediss://`) with `HELLO 3 AUTH`, KV/hash/list/TTL commands, single-write pipelining (`RedisPipeline`), Pub/Sub (`SUBSCRIBE`/`PUBLISH`/`redis_next_message`), bounded connection pooling (`RedisPool`), and distributed fixed-window rate limiting (`redis_rate_limit_allow`).

### Embedded SQLite 3.55.0 (`ext/sqlite`)

Add `- ext/sqlite (allow: alloc, io, fs)` to `## Dependencies`. Because `sqlite3.wasm` is compiled ahead-of-time directly into your native binary, your shipped executable has **zero dynamic library dependencies** (`libsqlite3.so` is not needed on the target host) and remains confined to the Plate's filesystem capability. Includes WAL + `busy_timeout` presets and SHA-256 checksum-verified migrations (`ext/sqlite/migrate`), plus a single-writer + bounded read-only reader pool (`ext/sqlite/pool`).

### Durable Cache & WAL (`ext/storage`)

- **`ext/storage/cache`**: TTL-bounded key-value cache with stale-on-error fallback (used by [`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather) so the UI stays responsive when upstream Open-Meteo calls fail).
- **`ext/storage/wal_kv`**: 4 KB-aligned append-only WAL with Castagnoli CRC-32C checksums and torn-tail recovery on top of `std/fs/log_arena`.

---

## 4. Resilience, Middleware & Observability

### HTTP Server & Client (`ext/http` + `ext/resilience`)

- **Default zero-allocation multi-core HTTP/1.1 app runtime (`ext/http/app`):** Start new web services, REST APIs, and Pave SSR apps with `ext/http/app::serve_app` (or `serve_app_listener` for `--port 0` / custom startup banners, or `app_worker_run` for per-worker mutable state like SQLite/Postgres connections). You get multi-core `SO_REUSEPORT` + `epoll`/`kqueue`/`io_uring`, pipelined batching, zero-copy `Request` slices (`req_is`, `req_path_suffix`, `req_query_i64`, `req_header_bytes`, `req_accepts_encoding`, `req_body_decoded`), reusable per-worker `JsonBuilder`/`StrBuf`/`DeflateScratch` writers (`res_text`, `res_i64`, `res_json`, `res_jb`/`res_send_jb`/`res_send_jb_auto_gzip`, `res_sb`/`res_send_sb`, `res_static_file`, `res_send_envelope`), lazy `4 MiB` large-request handling, and automatic per-request `(arena_scope ...)` reclamation with ~30 lines of handler code:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(fn handle
  (params (ref req app::Request) (mut res app::Response))
  (eff alloc clock fs io net rng)
  (ret unit)
  (body
    (if (call app::req_is req "GET" "/ping")
      (then (do (call app::res_text res 200 "pong")) (ret unit)))
    (if (and (call app::req_method_is req "GET") (call app::req_path_starts_with req "/user/"))
      (then
        (let out (call app::res_jb res))
        (do (call jb::json_begin_object out))
        (do (call jb::json_field_str out "user" (call app::req_path_suffix req "/user/")))
        (do (call jb::json_end_object out))
        (do (call app::res_send_jb_auto_gzip res req 200 out))
        (ret unit)))
    (ret unit))) ; unmatched routes automatically return 404

; In main: 0 workers auto-detects CPU cores; set use_uring=true for opt-in Linux io_uring
(ret (call app::serve_app "0.0.0.0" 8080 0 false (fn_ref app::AppHandler handle)))
```

</details>

- Wrap outbound REST calls with `ext/http/client` + `ext/resilience/backoff` (jittered retries honoring `Retry-After`) and `ext/resilience/breaker` (circuit breaking + token-bucket rate limiting). `https://` requests automatically negotiate HTTP/2 via TLS 1.3 ALPN `"h2,http/1.1"` with zero-reconnect HTTP/1.1 fallback (or direct multiplexed HTTP/2 + trailers via `ext/http/h2_client` and `ext/http/h2_server`).
- Compose inbound middleware cleanly with `ext/http/middleware`: negotiated `zstd > gzip > deflate` compression (with decompression bomb caps), CORS + preflight, security headers, and constant-time Bearer token checks.
- On Linux, `ext/http/app` and `ext/http/server` support opt-in multi-worker `io_uring` socket rings (demonstrated in [`benchmarks/web_frameworks/`](https://github.com/bradwestness/terrane/tree/main/benchmarks/web_frameworks) and [`benchmarks/tfb_bench/`](https://github.com/bradwestness/terrane/tree/main/benchmarks/tfb_bench)).

### Logging & OpenTelemetry (`ext/log` + `ext/otel`)

Zero global state and zero runtime cost when not imported:

- Propagate W3C `traceparent` headers and emit `Server-Timing` automatically via `ext/otel/http`.
- Expose Prometheus/OpenMetrics `/metrics` from lock-free atomic counters/histograms (`ext/otel/metrics`).
- Export traces, metrics, and correlated JSON logs over OTLP/HTTP JSON (`ext/otel/export`) configured via standard `OTEL_*` environment variables.

### Closure-Powered `ext/` Ergonomics (`lambda`, `fn_ref`, `call_fn`)

Terrane's first-class, capability-checked closures power higher-order patterns directly across `plates/ext/` without sacrificing Z3 verification or zero-GC compilation:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; 1. Atomic SQLite transactions (auto-COMMIT on >= 0, auto-ROLLBACK on < 0)
(let rc (call sq::with_tx db
          (lambda sq::TxFn (cap (title bytes)) (params (mut tx sq::SqliteDb))
            (if (not (call sq::exec_one_text tx "INSERT INTO notes(title) VALUES(?1)" title))
              (then (ret -1)))
            (ret (call sq::last_insert_rowid tx)))))

; 2. Composable HTTP middleware pipelines (pure `Only: alloc`)
(let pipeline (call mw::wrap_server_mw cfg
                (call mw::wrap_bearer_auth token
                  (call mw::chain_middleware custom_mw handler))))

; 3. gRPC unary interceptors & automatic response/error dispatch
(let svc (call gs::grpc_chain_interceptor auth_interceptor base_handler))
(let _sent (call gs::grpc_serve_unary conn call_in svc))

; 4. Jittered retries, circuit breakers & scoped HTTP request lifetimes
(let ok_code (call bo::retry_with 3 10 200 retry_op))
(let guarded (call br::breaker_call cb now_ms op))
(let resp (call sc::with_scope rt method path headers 5000 scoped_handler))
```

</details>

See [[Language Reference|Language-Reference]] for full `fn_type`, `fn_ref`, `closure`, `lambda`, and capability effect-row subtyping rules.

---

## 5. Importing Real-World Polyglot `.wasm` Libraries (`## Wasm`)

Terrane doesn't force you to rewrite mature libraries (SQLite, full-text search, stemmers, codecs) from scratch. Any language that compiles to Core Wasm 1.0 (Rust, C/C++, Zig, MoonBit) can dock into a Terrane Plate via a BLAKE3-pinned `## Wasm` declaration:

```markdown
## Wasm
- `search_engine` <- `wasm/search_engine.wasm` (blake3: `0098613c2fa2be79e71f2ff9ee334fac936d0f26f97f5098f392d29ef6caa9d7`)
```

When the imported `.wasm` has zero host imports, Terrane automatically infers `Only: alloc` — proving the third-party binary physically cannot touch the network, filesystem, or OS — and compiles it ahead-of-time straight into your native executable via Streaming Wasm-to-Native AOT.

See [`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot) for a complete working example importing a **131 KB Rust full-text search engine** (BurntSushi `fst` + Snowball Porter2 stemmer + Okapi BM25) into a Terrane CLI and Pave web search UI.

---

## 6. Cross-Compiling & Deploying

Every Terrane app compiles to a single static-style native executable with zero runtime dependencies across all 4 targets from any host OS:

```bash
# Host native binary
terrane build examples/notes --native --release -o dist/notes

# Cross-compile for Linux ARM64 (e.g. Raspberry Pi / AWS Graviton), macOS ARM64, or Windows x86-64
terrane build examples/notes --target linux-arm64   --release -o dist/notes-linux-arm64
terrane build examples/notes --target macos-arm64   --release -o dist/notes-macos-arm64
terrane build examples/notes --target windows-x86_64 --release -o dist/notes-win64.exe
```

## Related Guides

- [[Extensions (`plates/ext/` & `ffi/`)|Extensions]] — Complete consumer usage guides for all 36 `ext/` sub-plates (HTTP/TLS/gRPC, Auth & CEL, SQL & Storage, NoSQL/Analytics/Search/S3, Kafka/NATS/AMQP, Browser Wasm, Host/Config/CLI/OTel/Resilience, XML/Testcontainers/Bench) and 14 `ffi/` native bindings
- [[Pave Web Framework|Pave-Web-Framework]] — Compile-time verified HTML/XML/SVG templates, fingerprinted assets, zero-CDN Terrane WebAssembly HATEOAS, and `terrane dev` hot reload
- [[Standard Library & Async|Standard-Library-and-Async]] — Complete `std/` tier breakdown, structured `scope`/`join`/`race`, and deterministic simulation
- [[CLI Reference|CLI-Reference]] — Every `terrane` command and flag
