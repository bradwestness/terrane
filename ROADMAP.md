# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene), the Performance "Pit of Success" series (slice-native `std/`/`ext/`, `ext/http/app`, Phase 3 compiler/runtime speedups, zero-copy headers, opt-in Brotli, and slice-native `terrane gen` codecs), capability-gated C FFI (`plates/ffi/*`), and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Now — Feature Demo Video Series
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds on `site/videos.html`) showcasing Terrane's distinctive capabilities *(Episodes 1 Overview, 2 Pave Web, and 3 Wasm by Design & HttpArena are live)*:
  - *Built-In Profiler & Zero-Alloc Regression Gates* (`terrane profile --flamegraph/--allocs/--diff` CI performance gates and flamegraph inspection).
  - *Zero-Electron Cross-Platform Desktop Apps* (`examples/host_telemetry` — `ffi/pave_desktop/app` + compile-time `views/*.html` + `ext/pave/webview`, macOS AppKit/WKWebView + menubar + Keychain, Linux GTK/WebKit + D-Bus SNI tray, Windows WebView2).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Weir & Verified Rules Engine on Kafka* (`ext/weir` + `ext/rules` + `examples/ruleflow` — `terrane init --weir`, agent-assisted `weir-architect` MCP design loop, live `terrane dev` hot-reload, interactive `/simulate` What-If UI, per-rule `.trn.v.md` Z3 proofs, `ext/kafka`, `ext/cel`, and live Kafka Testcontainers).
  - *Follow-up demos:* Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`).

## Next — Upstream Benchmark Tracking
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open `v0.15.0` upstream submissions (`http-arena/HttpArena#2188` and `the-benchmarker/web-frameworks#11071`), address any maintainer feedback, and record published official leaderboard results once merged.

## Later — Pave Mobile, 1.0 Launch & Ecosystem
- **Pave Mobile Phase 2 (iOS `ios-arm64` & In-Process JNI, `plates/ffi/pave_mobile/`):** Build on Phase 1's shipped TLV command-buffer runtime (`ffi/pave_mobile/app`), `examples/mobile_notes`, and zero-NDK Android Gradle bundler (`terrane bundle --target android-arm64`) by adding `ios-arm64` static archive emission (`libapp.a`) + thin Swift `WKWebView` shell (`terrane bundle --target ios-arm64`), in-process Android JNI `.so` / EncryptedSharedPreferences Keystore support reusing the exact same binary TLV format, and `terrane init --mobile`.
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc (explicitly documenting monomorphic `.trn` IR, Wasm-aligned signed/unsigned ops, and registry-free OCI distribution as intentional design choices); prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Durable Background Job Queues & Spec Coverage Tooling:** Postgres/SQLite-backed transactional outbox and durable background job queues (`ext/jobs`) with retries, backoff, and dead-letter handling for Pave and Weir apps, plus `.trn.v.md` spec/branch coverage reporting and native crash symbolication.
