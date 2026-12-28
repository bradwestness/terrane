# Building Apps & Architecture (`plates/ext/` & Polyglot Wasm)

Once you have the basics from [[Getting Started|Getting-Started]], this guide covers how Terrane applications are structured: the `std/` vs. `ext/` vs. `ffi/` layering model, declarative spec sections (`## Config`, `## Services`, `## Routes`, `## Grpc`, `## GraphQL`, `## OData`), closure ergonomics, importing Polyglot `.wasm` libraries, and cross-compilation / containers.

For runnable consumer guides covering specific libraries (HTTP/TLS/gRPC, GraphQL/OData, SQL/NoSQL, Kafka/NATS/AMQP/Service Bus, Auth/CEL, Caching, Durable Jobs, Decision Models, Browser Wasm, Observability, and FFI), see the **[[Extensions Directory|Extensions]]**.

> **Spec-first workflow:** Humans author `_plate.trn.v.md` and `<module>.trn.v.md` boundaries (`## Permissions`, `## Dependencies`, `## Config`, `## Services`, `## Routes`, `## Grpc`, `## GraphQL`, `## OData`, `## Wasm`, `## Behavior`). AI agents query `terrane_std_catalog` (`scope: "all"`) via [[MCP Compiler Oracle|MCP-Oracle]] to inspect library signatures and synthesize `.trn/` behind the scenes.

---

## 1. `std/` vs. `ext/` vs. `ffi/` Layering

Terrane mechanically enforces strict unidirectional layering in CI (`./scripts/check-file-sizes.sh`):

- **`plates/std/`** (**97** terranes across **23** sub-plates, tight `<= 32 KB` Wasm ceiling): unopinionated primitives, wire codecs (`json`, `toml`, `proto`, `compress`, `html`, `crypto`, `xml`, `cel`), and OS/DST capability wrappers (`io`, `fs`, `net`, `http`, `time`, `rand`, `proc`, `async`, `sim`). Never depends on `ext/` or `ffi/`.
- **`plates/ext/`** (**45** sub-plates): opinionated, Z3-verified application batteries (Pave, Weir, HTTP/TLS/gRPC, GraphQL/OData, SQL/NoSQL, Messaging, Cache, Jobs, Decision Models, Auth/CEL/Rules, Browser Wasm, OTel) built strictly on `std/` with zero ambient authority.
- **`plates/ffi/`** (**2** app shells — `ffi/pave_desktop`, `ffi/pave_mobile` — plus capability-gated native C-ABI/OS bindings): strictly quarantined behind `Only: ffi`.

---

## 2. Declarative Spec Sections

Declare application wiring directly in `_plate.trn.v.md` and `main.trn.v.md` so the compiler verifies boundaries and generates boilerplate safely:

### Typed Configuration (`## Config`)

Declare typed settings, defaults, ranges, and `secret` fields; `ext/config` loads them in 12-factor order (`defaults < config.toml < .env < ENV < *_FILE < CLI`) and ensures secrets always render `[REDACTED]`:

```markdown
## Config
- `PORT`: `int` (default: `8080`, range: `1..65535`)
- `DB_PATH`: `string` (default: `notes.db`)
- `API_TOKEN`: `secret` (optional)
```

### Lifecycle & Scoped Services (`## Services`)

Declare singletons and per-request scoped dependencies in `_plate.trn.v.md`; `ext/host` manages startup, `/healthz` & `/readyz`, OS signals (`SIGINT`/`SIGTERM`), and graceful drain in a Z3-verified monotonic state machine:

```markdown
## Services
- `db`: singleton `ext/sqlite/db::SqliteDb`
- `req`: scoped `ext/host/scope::RequestScope`
```

### REST, OpenAPI & `.http` Companions (`## Routes`)

Declare REST routes in `main.trn.v.md` to generate OpenAPI 3.1 schemas and runnable `.http` request collections in one command:

```bash
terrane openapi examples/notes -o notes-openapi.json --http notes.http
```

### GraphQL & OData v4 Contracts (`## GraphQL`, `## OData`)

Keep public API contracts visible at the top level (`schema.graphql`, `metadata.csdl.xml`) and generate drift-locked Terrane contract plates + `.http` companions with `terrane gen`:

```bash
terrane gen graphql examples/notes --check
terrane gen odata examples/orderhub --check
```

See [[GraphQL, OData v4 & Unified Query Pushdown|Ext-GraphQL-OData-and-API-Query]] for CEL authorization, Row-Level Security pushdown, mutations, and zero-CDN Playgrounds.

### Compile-Time Protobuf & gRPC (`## Grpc`)

Declare `.proto` schemas and handler bindings in `_plate.trn.v.md` to synthesize verified Protobuf v3 codecs (`<plate>/grpc`, attenuated to `Only: alloc`) and a `<plate>/grpc_server::grpc_dispatch` router with built-in Health Checking and Reflection:

```markdown
## Grpc
- `proto/greeter.proto`
- `greeter.Greeter/SayHello` -> `handlers::say_hello`
```

---

## 3. Closure-Powered Ergonomics (`lambda`, `fn_ref`, `call_fn`)

Terrane's capability-checked closures power clean higher-order APIs across `plates/ext/` without sacrificing Z3 verification or zero-GC compilation:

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

; 3. Jittered retries, circuit breakers & scoped HTTP request lifetimes
(let ok_code (call bo::retry_with 3 10 200 retry_op))
(let guarded (call br::breaker_call cb now_ms op))
(let resp (call sc::with_scope rt method path headers 5000 scoped_handler))
```

</details>

See [[Language Reference|Language-Reference]] for full `fn_type`, `fn_ref`, `closure`, `lambda`, and capability effect-row subtyping rules.

---

## 4. Importing Polyglot `.wasm` Libraries (`## Wasm`)

You don't have to rewrite mature libraries (SQLite, full-text search, stemmers, codecs) from scratch. Any language compiling to Core Wasm 1.0 (Rust, C/C++, Zig, MoonBit) can dock into a Terrane Plate via a BLAKE3-pinned `## Wasm` declaration:

```markdown
## Wasm
- `search_engine` <- `wasm/search_engine.wasm` (blake3: `0098613c2fa2be79e71f2ff9ee334fac936d0f26f97f5098f392d29ef6caa9d7`)
```

When the imported `.wasm` has zero host imports, Terrane automatically infers `Only: alloc` — proving the third-party binary physically cannot touch the network, filesystem, or OS — and compiles it ahead-of-time into your native executable via Streaming Wasm-to-Native AOT. See [`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot) for a 131 KB Rust `fst` + Snowball + BM25 search engine imported into Terrane.

---

## 5. Cross-Compiling, Containers & Out-of-Band Plate Updates

Every Terrane app compiles to a single standalone native executable across all 4 targets from any host OS, or packages directly into a daemonless non-root `FROM scratch` OCI image tarball:

```bash
# Host native binary
terrane build examples/notes --native --release -o dist/notes

# Cross-compile from any OS
terrane build examples/notes --target linux-arm64    --release -o dist/notes-linux-arm64
terrane build examples/notes --target macos-arm64    --release -o dist/notes-macos-arm64
terrane build examples/notes --target windows-x86_64 --release -o dist/notes-win64.exe

# Daemonless deterministic FROM scratch OCI container tarball (no Docker required)
terrane bundle examples/notes --target oci -o dist/notes.oci.tar

# Keep GHCR-published ext/* and ffi/* Plates up to date & audited out-of-band
terrane outdated && terrane update && terrane audit
```

## Related Guides

- **[[Extensions Directory|Extensions]]** — All **45** `ext/*` sub-plates and **2** `ffi/*` sub-plates organized by topic
- **[[Pave Framework|Pave-Web-Framework]]** — Full-stack Web, Desktop, and Mobile apps
- **[[Weir Framework|Weir]]** — Fault-isolated multi-source event routing, rules, and decision valves
- **[[Docker, Compose & OCI Images|Docker-and-Containers]]** — `terrane bundle --target oci`, `terrane gen docker`, and `terrane dev --compose`
- **[[CLI Reference|CLI-Reference]]** — Every `terrane` command and flag
