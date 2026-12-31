# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane `1.0` is live with frozen core IR, VerifiedMark binding, `std/` API, CLI, and MCP contracts. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now — Weir 1.2.0 QoL Batteries
- **Weir 1.2.0 Testing, Durable DLQ & Flow Batteries:**
  - Zero-socket deterministic in-memory `ext/weir/testing` harness (`WeirTestHarness`: inject events, trip/recover sinks, advance virtual clock, assert routing/DLQ/conservation).
  - Pluggable crash-surviving DLQ + automatic stock checkpointing (`ext/weir/persist` over `ext/sqlite` with poison-pill attempt caps & startup restore).
  - Flow semantics batteries: conservation-preserving micro-batch sink accumulator (`ext/weir/batch`), material delay / scheduled retry queue & per-key token-bucket rate limiter (`ext/weir/delay`), and IANA timezone-aware DST-safe cron (`weir_host_spawn_cron_tz` via `ext/time/zone`).
- **Weir 1.2.0 Ops Console v2 & Modernized `terrane init --weir`:**
  - Admin-token-protected live ops mutations (`POST /api/workers/:name/{pause,resume}`, `POST /api/valves/:id/override`, `POST /api/sinks/:id/reset-breaker`, `POST /api/dlq/:id/discard`, `POST /api/inject`).
  - Upgraded `ext/weir/ui`: live color-coded inline SVG topology directly on `/` (zero external Mermaid JS), interactive DLQ inspector table with per-row Replay & Discard, "Send Test Event" panel, and multi-curve `/simulate` (constant, step burst, ramp, sine wave, sink-outage window, A/B damping diff).
  - Modernized `terrane init --weir` scaffolding `WeirHost` + `ext/weir/http_host` + `## Models` typed payload binding + `ext/weir/testing`.

## Now — Feature Demo Video Series
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds on `site/videos.html`) showcasing Terrane's distinctive capabilities *(Episodes 1–5 are live: Overview, Pave Web, Wasm by Design & HttpArena, 17 KB OCI Containers, and Pave Desktop)*:
  - *Production Diagnostics: Profiler, Spec Coverage & DWARF Crash Symbolication* (`terrane profile --flamegraph/--allocs/--diff` CI zero-alloc regression gates, `terrane coverage` `.trn.v.md` spec + branch LCOV/JSON reporting, and `terrane symbolize` pure-Terrane DWARF v4 / `TRNLINE1` crash trace symbolication).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Weir & Verified Rules Engine on Kafka* (`ext/weir` + `ext/rules` + `examples/ruleflow` — `terrane init --weir`, agent-assisted `weir-architect` MCP design loop, live `terrane dev` hot-reload, interactive `/simulate` What-If UI, per-rule `.trn.v.md` Z3 proofs, `ext/kafka`, `ext/cel`, and live Kafka Testcontainers).
  - *Follow-up demos:* Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`).

## Next — Upstream Benchmarks & Hardware Crypto Acceleration
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open upstream submissions (`http-arena/HttpArena#2188` and `the-benchmarker/web-frameworks#11071`), update the upstream HttpArena submission to Terrane `v1.1.0` (25 profiles including `baseline-h3`, `static-h3`, and Linux kTLS offload) once `v1.1.0` is published, and record published official leaderboard results.
- **Native Hardware Crypto & Batched UDP Codegen (`v1.2.0`):** Add native x86-64 AES-NI/PCLMULQDQ & ARM64 Crypto instructions plus batched `recvmmsg`/`sendmmsg` and UDP GSO (`UDP_SEGMENT`) in `plates/native/` so userspace TLS 1.3 and QUIC/HTTP/3 saturate multi-gigabit workloads even on hosts without Linux kTLS.

## Later — Post-1.0 Ecosystem & Launch Media

- **Bitumen — Pure-Terrane Client-Side Wasm SPA Framework (`ext/bitumen` on `ext/browser` + Tarmac `views/*`):**
  - Build **Bitumen**, a zero-Node, Z3-verified client-side SPA plate (`Only: alloc, dom`) layered cleanly on `ext/browser/{bridge,dom,ux,net,storage}` and **Tarmac** compile-time `views/*` templates: Elm/TEA-style Z3-provable `update(state, msg) -> state` transitions, keyed DOM patching, History API client-side routing, and deterministic `std/sim` session replay for offline-first and rich client apps alongside **Pave** and **Slipform**.

- **1.0 Launch Media:**
  - Publish a concise technical launch post + 90-second launch trailer video (live Z3 proof & counterexample, 17 KB `FROM scratch` OCI image, and Pave/Weir highlights) for Show HN, Lobste.rs, and `r/ProgrammingLanguages`.
