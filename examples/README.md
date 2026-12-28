# Terrane Examples

Curated, substantial sample applications demonstrating how real-world CLIs, full-stack Pave web
apps, polyglot AOT WebAssembly libraries, and high-concurrency network servers are built, verified
with Z3, and compiled into standalone native executables in **Terrane**.

The core standard library, extension plates, compiler, native backends, Wasm runtime, and CLI live
under [`plates/`](../plates/).

## Flagship Examples

| Project | What It Demonstrates | Capabilities |
| --- | --- | --- |
| [`examples/greeter/`](greeter/README.md) | **60-Second Verified CLI** — TTY-aware interactive prompts, `--help`/`--version`, flags/options, Z3 proofs, and native / Wasm / Component / `--target llvm` builds. | `alloc, io` |
| [`examples/notes/`](notes/README.md) | **Full-Stack Local-First Web + CLI App** — **Pave** native Terrane Wasm HATEOAS UI (`views/*.html`, `## Assets` CSS + Lucide SVGs, zero third-party JS), embedded file-backed **SQLite 3.55.0** (`ext/sqlite/db`), declarative `## Config` + `## Services` + `## Routes` (`/healthz`/`/readyz`), JSON REST API, and dual-mode CLI (`add`/`list`/`delete`). | `alloc, io, fs, clock, net` |
| [`examples/weather/`](weather/README.md) | **External-API Dashboard + RSS Feed + CLI** — Live Open-Meteo HTTPS client (`ext/http/client` with retries, circuit breaker, and bomb-capped compression), disk TTL cache with stale fallback (`ext/storage/cache`), Pave HTML + strict XML RSS 2.0 templates, and `terrane dev` hot reload. | `alloc, clock, rng, fs, http, io, net` |
| [`examples/skypulse/`](skypulse/README.md) | **Live Bluesky Jetstream Radar (SSE + `wss://` + Browser Terrane Wasm + 3D Word Cloud)** — Connects natively to Bluesky's public Jetstream firehose over pure-Terrane TLS 1.3 WebSockets (`ext/http/ws`), fans out multi-event SSE (`ext/http/stream`) to a Pave telemetry & Topic Duel console, runs a 4.3 KB zero-import Terrane `.wasm` chart renderer (`ext/browser`), and drives an interactive **3D Trending Word Cloud** (Three.js + automatic 3D Canvas fallback) via bidirectional JS ↔ Terrane closure interop (`Only: alloc, dom`). | `alloc, clock, rng, fs, io, net` *(browser modules: `Only: alloc` / `Only: alloc, dom`)* |
| [`examples/peercall/`](peercall/README.md) | **Private 1:1 Video Call, Chat & File Drop PWA** — Zero-inline-JS **Pave** PWA using `ext/browser/{pwa,device}` (Manifest + Service Worker, Camera & Mic `getUserMedia`, 1:1 WebRTC, Files API, Web Notifications, Clipboard) and a pure-Terrane RFC 6455 WebSocket room signaling server (`ext/http/ws`), driven by a 20 KB Z3-verified browser `.wasm` controller. | `alloc, clock, rng, fs, io, net` *(client: `Only: alloc, dom`)* |
| [`examples/host_telemetry/`](host_telemetry/README.md) | **Cross-Platform Host Telemetry Tray & WebView Monitor** — Separates a pure Z3-verified core (`Only: alloc`, zero `ffi`: flap-free hysteresis/cooldown alert FSM, dark-mode SVG area sparklines, Pave HTML WebView popup, tray tooltip, CSV export) from a ~78 KB native desktop shell wiring `ffi/{telemetry,tray,webview,notify,dialog,keychain,sqlite}` across Linux, macOS, and Windows. | `alloc, io, clock, fs, ffi` *(core: `Only: alloc`)* |
| [`examples/ruleflow/`](ruleflow/README.md) | **Verified Payment Event Rules Engine & Kafka Router** — Built on the Z3-verifiable NRules-style **`ext/rules`** library (`FactMemory` forward chaining, priority-dominant `agenda_merge`/`agenda_resolve`, compile-time `agenda_has_conflict` proofs, and RFC 8259 `RuleAudit` traces), separating a pure Z3-proved decision core (`Only: alloc`: total routing, sanctions & fraud dominance, dynamic `ext/cel` monotonicity, money conservation `fee + net == amount`) from a thin `ext/kafka/cluster` streaming router (`CODEC_ZSTD` + live `apache/kafka:3.9.0` Testcontainers suite). | `alloc, clock, fs, io, net, rng` *(engine: `Only: alloc`)* |
| [`examples/orderhub/`](orderhub/README.md) | **Northstar Wholesale B2B Order Hub (Multi-Source Weir Case Study)** — Full production-grade **Weir** service in one binary (`WeirHost` + `WeirHttpHost`) combining 4 heterogeneous sources (HTTP `/api/orders` & `/webhooks/checkout`, Kafka `orders.edi`, NATS `warehouse.events`, PostgreSQL `FOR UPDATE SKIP LOCKED` jobs via `ext/weir/conn_pg_jobs`), atomic PostgreSQL `orderhub_orders` + `_terrane_outbox` commits (`pg_with_tx`), Redis L2 credit caching, Z3-proved B2B pricing & rule dominance (`Only: alloc`), a rules-first hybrid decision valve (`ext/weir/valve_decision`), and `terrane gen docker` `compose.yaml` + `FROM scratch` `Dockerfile`. | `alloc, async, clock, fs, http, io, net, rng` *(core/weir: `Only: alloc`)* |
| [`examples/polyglot/`](polyglot/README.md) | **Polyglot Full-Text Search Engine (`## Wasm` AOT)** — Imports a real BLAKE3-pinned Rust Lucene-style search engine (**BurntSushi `fst` v0.4.7** + **`rust-stemmers` v1.2.0** Snowball Porter2 + **Okapi BM25**) under strict `Only: alloc` confinement, compiled ahead-of-time into a single native CLI + live Pave search server. | `alloc, io, fs, clock, net` *(engine: `Only: alloc`)* |
| [`benchmarks/tfb_bench/`](../benchmarks/tfb_bench/README.md) | **High-Concurrency Systems & Benchmarks** — Multi-core `SO_REUSEPORT` TechEmpower HTTP/1.1 server (`epoll`/`kqueue` + opt-in Linux `io_uring` multishot `--uring`, C10K single-worker, Pave streaming templates, embedded SQLite 3.55.0, and built-in `ext/bench/http` load generator). | `alloc, async, clock, fs, io, net, rng` |
| [`examples/snippets/`](snippets/README.md) | **VerifiedMark Language & Playground Specs** — Single-module specs powering the docs and interactive browser WebAssembly playground (`order_fsm`, `async_hedged_fetch`, `retry_broker`, `telemetry_sim`, `ring_math`, etc.). | varies |

## Quick Start

```bash
# 1. Verify and run the 60-second CLI starter
terrane verify examples/greeter
terrane run examples/greeter -- --greeting Howdy --loud Alice

# 2. Search Terrane's own docs/ using the AOT-compiled Rust FST + Snowball + BM25 search engine
terrane build examples/polyglot --native -o /tmp/polyglot
/tmp/polyglot search --dir docs "formal verification proofs"
/tmp/polyglot suggest --dir docs "webassemby"
/tmp/polyglot serve --dir docs --port 8080

# 3. Run the Pave + SQLite Notes app (CLI + Web UI + JSON API)
terrane build examples/notes --native -o /tmp/notes
/tmp/notes add "Ship Terrane 1.0" --tag milestone --db-dir /tmp/notes_data
/tmp/notes --port 8080 --db-dir /tmp/notes_data

# 4. Run the Open-Meteo Weather dashboard with live hot reload
terrane dev examples/weather -- serve --dev --port 8080

# 5. Launch the live Bluesky Jetstream SSE + Browser Wasm radar console
terrane build examples/skypulse --native -o /tmp/skypulse
/tmp/skypulse serve --port 8080

# 6. Verify and run the Kafka event rules engine or multi-source B2B Order Hub Weir case study
terrane verify examples/ruleflow && terrane run examples/ruleflow -- demo
terrane verify examples/orderhub && terrane test examples/orderhub && terrane run examples/orderhub -- demo
# Live multi-broker stack (PostgreSQL + Kafka + NATS + Redis):
terrane dev examples/orderhub --compose -- serve --port 8080

# 7. Benchmark multi-core epoll / Linux io_uring HTTP/1.1 throughput
python3 scripts/bench-techempower.py
```
