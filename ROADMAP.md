# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene), the Performance "Pit of Success" series (slice-native `std/`/`ext/`, `ext/http/app`, Phase 3 compiler/runtime speedups, zero-copy headers, opt-in Brotli, and slice-native `terrane gen` codecs), capability-gated C FFI (`plates/ffi/*`), and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Now — Feature Demo Video Series
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds on `site/videos.html`) showcasing Terrane's distinctive capabilities *(Episodes 1 Overview, 2 Pave Web, and 3 Wasm by Design & HttpArena are live)*:
  - *17 KB `FROM scratch` Containers Without Docker* (`terrane bundle --target oci|oci-multi` daemonless deterministic non-root `65532:65532` OCI tarballs loaded live with Podman/Docker, `terrane plate push --image` direct multi-arch GHCR push, `terrane gen docker` auto-wired `Dockerfile` + `compose.yaml`, and `terrane dev --compose` backing-service orchestration with `127.0.0.1` env rewriting).
  - *Production Diagnostics: Profiler, Spec Coverage & DWARF Crash Symbolication* (`terrane profile --flamegraph/--allocs/--diff` CI zero-alloc regression gates, `terrane coverage` `.trn.v.md` spec + branch LCOV/JSON reporting, and `terrane symbolize` pure-Terrane DWARF v4 / `TRNLINE1` crash trace symbolication).
  - *Zero-Electron Cross-Platform Desktop Apps* (`examples/host_telemetry` — `ffi/pave_desktop/app` + compile-time `views/*.html` + `ext/pave/webview`, macOS AppKit/WKWebView + menubar + Keychain, Linux GTK/WebKit + D-Bus SNI tray, Windows WebView2).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Weir & Verified Rules Engine on Kafka* (`ext/weir` + `ext/rules` + `examples/ruleflow` — `terrane init --weir`, agent-assisted `weir-architect` MCP design loop, live `terrane dev` hot-reload, interactive `/simulate` What-If UI, per-rule `.trn.v.md` Z3 proofs, `ext/kafka`, `ext/cel`, and live Kafka Testcontainers).
  - *Follow-up demos:* Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`).

## Next — Upstream Benchmark Tracking
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open `v0.15.0` upstream submissions (`http-arena/HttpArena#2188` and `the-benchmarker/web-frameworks#11071`), address any maintainer feedback, and record published official leaderboard results once merged.

## Later — 1.0 Readiness, Ecosystem & Public Launch

Concrete milestones gating a `1.0.0-rc.1` -> `1.0.0` release:

- **Bitumen — Pure-Terrane Client-Side Wasm SPA Framework (`ext/bitumen` on `ext/browser` + Tarmac `views/*`):**
  - Build **Bitumen**, a zero-Node, Z3-verified client-side SPA plate (`Only: alloc, dom`) layered cleanly on `ext/browser/{bridge,dom,ux,net,storage}` and **Tarmac** compile-time `views/*` templates: Elm/TEA-style Z3-provable `update(state, msg) -> state` transitions, keyed DOM patching, History API client-side routing, and deterministic `std/sim` session replay for offline-first and rich client apps alongside **Pave** and **Blacktop**.

- **Public 1.0 Launch, Release & Launch Media:**
  - Verify the 4-platform Clean-Room Release Gate (`.github/workflows/clean-room-gate.yml`), cut `v1.0.0-rc.1` -> `v1.0.0` with SLSA provenance attestations, and promote `scripts/stage0-toolchain.lock`.
  - Publish a concise technical launch post + 90-second launch trailer video (live Z3 proof & counterexample, 17 KB `FROM scratch` OCI image, and Pave/Weir highlights) for Show HN, Lobste.rs, and `r/ProgrammingLanguages`.
