# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene), the Performance "Pit of Success" series (slice-native `std/`/`ext/`, `ext/http/app`, Phase 3 compiler/runtime speedups, zero-copy headers, opt-in Brotli, and slice-native `terrane gen` codecs), capability-gated C FFI (`plates/ffi/*`), and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Now — Weir (Verified Stocks & Flows Framework) & Feature Demo Video Series
- **Weir (`plates/ext/weir`) — Z3-Verified Stocks, Flows & Systems-Thinking Framework:** Sibling framework to Pave turning Mermaid `flowchart` topologies and VerifiedMark specs into verified, single-binary event-flow systems without polluting the core compiler TCB *(Phase 1 pure Z3 `ext/weir/{stock,graph,sim}` shipped)*:
  - *Phase 2 — Mermaid-to-Terrane Generator (`terrane gen weir` in `plates/cli/gen/`):* Parse Mermaid `flowchart` topologies directly from human-authored `.trn.v.md` specs, validate node capability ceilings and feedback damping, and generate typed `WeirGraph` wiring + Z3 stock/routing proof stubs.
  - *Phase 3 — Live Connectors, Pave Control-Plane UI & RuleFlow Rewrite (`ext/weir/{runtime,ui}`, `examples/ruleflow`):* Wire thin capability-scoped adapters over `ext/kafka`, `ext/nats`, `ext/amqp`, `ext/http/app` (webhooks), `ext/host/cron`, `ext/postgres`/`ext/sqlite` (durable SQL stocks), and `ext/resilience`, add an optional zero-Node **Pave** live SSE topology & stock monitor dashboard, and rewrite `examples/ruleflow` onto Weir + per-rule `ext/rules` specs.
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds) showcasing Terrane's distinctive capabilities:
  - *Verified-to-Bare-Metal Performance & Built-In Profiler* (HttpArena / `web-frameworks` benchmark numbers, `io_uring`, pure-Terrane gzip, `terrane profile --flamegraph/--allocs/--diff` zero-alloc regression gates).
  - *Native Cross-Platform Desktop Apps Without Electron* (`examples/host_telemetry` — macOS AppKit/WKWebView + menubar + Keychain, Linux GTK/WebKit, Windows WebView2).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Weir & Verified Rules Engine on Kafka* (`ext/weir` + `ext/rules` + `examples/ruleflow` — Mermaid stocks-and-flows, per-rule `.trn.v.md` Z3 proofs, `ext/kafka`, `ext/cel`, and live Kafka Testcontainers).
  - *Follow-up demos:* Browser Wasm & zero-JS PWAs/WebRTC (`examples/peercall`, `examples/skypulse`), Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`). *(Pave Full-Stack Web Framework video rendered and ready for YouTube upload/embed.)*

## Next — Upstream Benchmark Tracking
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open upstream submissions (`http-arena/HttpArena#2176` and `the-benchmarker/web-frameworks#11071`), publish `v0.14.0` GHCR image for full HTTP/1.1 compliance (`170/170`) and non-blocking pipelined Postgres multiplexing, address any maintainer feedback, and record published official leaderboard results.

## Later — 1.0 Launch & Ecosystem
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, unsigned integer types, DWARF source-line debugger/coverage tooling, durable background job queues, and a package registry.
