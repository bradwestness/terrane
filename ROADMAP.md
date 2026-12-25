# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene), the Performance "Pit of Success" series (slice-native `std/`/`ext/`, `ext/http/app`, Phase 3 compiler/runtime speedups, zero-copy headers, opt-in Brotli, and slice-native `terrane gen` codecs), capability-gated C FFI (`plates/ffi/*`), and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Now — Showcase Examples & Feature Demo Videos
- **Verified Event Rules Engine & Kafka Router Example (`examples/ruleflow`):** Build an event-driven rules engine that consumes messages from Kafka (`ext/kafka` with multi-broker routing and zstd), applies dynamic policy overrides (`ext/cel`), transforms payloads, and routes events to destination topics or a dead-letter queue. Separate the pure decision core into a zero-I/O Plate (`Only: alloc`) demonstrating high-level VerifiedMark/Z3 business-logic proofs—total routing exhaustiveness, fraud/sanction priority dominance over VIP or auto-approve paths, monetary threshold safety invariants, and overflow-safe bounded fee/transform math—verified with both deterministic offline replay tests and a dispatchable real-Kafka `ext/testcontainers` integration test.
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds) showcasing Terrane's distinctive capabilities:
  - *Pave Full-Stack Web Framework* (`examples/notes` — zero Node/JS build, compile-time layouts/partials/XSS proofs, Google OAuth2/PKCE + JWKS, AEAD sessions, SSE/WS PubSub, zero-socket tests).
  - *Verified-to-Bare-Metal Performance & Built-In Profiler* (HttpArena / `web-frameworks` benchmark numbers, `io_uring`, pure-Terrane gzip, `terrane profile --flamegraph/--allocs/--diff` zero-alloc regression gates).
  - *Native Cross-Platform Desktop Apps Without Electron* (`examples/host_telemetry` — macOS AppKit/WKWebView + menubar + Keychain, Linux GTK/WebKit, Windows WebView2).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Verified Event Rules Engine on Kafka* (high-level VerifiedMark/Z3 business-rule proofs + `ext/kafka` + `ext/cel` once `examples/ruleflow` lands).
  - *Follow-up demos:* Browser Wasm & zero-JS PWAs/WebRTC (`examples/peercall`, `examples/skypulse`), Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`).

## Next — Upstream Web Benchmark Merge & Leaderboard Tracking
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open upstream submissions (`http-arena/HttpArena#2176` and `the-benchmarker/web-frameworks#11071`, pinned to `ghcr.io/bradwestness/terrane:0.13.0`), address any maintainer feedback, and record published official leaderboard results.

## Later — 1.0 Launch & Ecosystem
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, unsigned integer types, DWARF source-line debugger/coverage tooling, durable background job queues, and a package registry.
