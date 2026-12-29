# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane `1.0` is live with frozen core IR, VerifiedMark binding, `std/` API, CLI, and MCP contracts. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now — Feature Demo Video Series
- **Terrane Deep-Dive Feature Demo Video Series:** Produce focused 1080p YouTube feature demos (matched to `site/`'s geological/editorial visual theme, with live CLI/app outputs, thumbnails, and site embeds on `site/videos.html`) showcasing Terrane's distinctive capabilities *(Episodes 1 Overview, 2 Pave Web, and 3 Wasm by Design & HttpArena are live)*:
  - *17 KB `FROM scratch` Containers Without Docker* (`terrane bundle --target oci|oci-multi` daemonless deterministic non-root `65532:65532` OCI tarballs loaded live with Podman/Docker, `terrane plate push --image` direct multi-arch GHCR push, `terrane gen docker` auto-wired `Dockerfile` + `compose.yaml`, and `terrane dev --compose` backing-service orchestration with `127.0.0.1` env rewriting).
  - *Production Diagnostics: Profiler, Spec Coverage & DWARF Crash Symbolication* (`terrane profile --flamegraph/--allocs/--diff` CI zero-alloc regression gates, `terrane coverage` `.trn.v.md` spec + branch LCOV/JSON reporting, and `terrane symbolize` pure-Terrane DWARF v4 / `TRNLINE1` crash trace symbolication).
  - *Zero-Electron Cross-Platform Desktop Apps* (`examples/host_telemetry` — `ffi/pave_desktop/app` + compile-time `views/*.html` + `ext/pave/webview`, macOS AppKit/WKWebView + menubar + Keychain, Linux GTK/WebKit + D-Bus SNI tray, Windows WebView2).
  - *Zero-Trust Capability Ceilings & CEL Policies* (compile-time `## Permissions` enforcement with structured JSON diagnostics paired with `ext/cel` runtime authorization).
  - *100% Self-Hosted, Zero-LLVM Bootstrap* (`Stage 1 == Stage 2` bit-exact fixed point across 4 OS/arch targets and 5 capability-scoped toolchain binaries).
  - *Weir & Verified Rules Engine on Kafka* (`ext/weir` + `ext/rules` + `examples/ruleflow` — `terrane init --weir`, agent-assisted `weir-architect` MCP design loop, live `terrane dev` hot-reload, interactive `/simulate` What-If UI, per-rule `.trn.v.md` Z3 proofs, `ext/kafka`, `ext/cel`, and live Kafka Testcontainers).
  - *Follow-up demos:* Deterministic Simulation Testing (`std/sim`) + enterprise Testcontainers, and the agent-first MCP Oracle (`terrane-mcp`).

## Next — Upstream Benchmarks & `v1.1.0` Networking / TLS Performance
- **Upstream Benchmark PR Follow-Through (`HttpArena` & `the-benchmarker/web-frameworks`):** Track open upstream submissions (`http-arena/HttpArena#2188` and `the-benchmarker/web-frameworks#11071`), close Tier 1 cleartext HttpArena profile gaps on `1.0.0` (`async`, `connections-1m`, `json`, `echo-ws*`, `baseline-h2c`, `unary-grpc`), and record published official leaderboard results once merged.
- **Out-of-Band `ext/tls` RSA-2048 & ECDSA P-256 Server Signing (ships on `1.0.0`):** Add pure-Terrane `rsa_pss_rsae_sha256` (`0x0804`) and `ecdsa_secp256r1_sha256` (`0x0403`) TLS 1.3 server `CertificateVerify` signing plus non-blocking epoll TLS framing in `plates/ext/tls` (unlocking HttpArena `json-tls`, `8gbit`, `baseline-h2`, `static-h2`, and `unary-grpc-tls`), with optional promotion of RSA/ECDSA signing into `std/crypto` in `v1.1.0`.
- **TLS 1.3 Bulk-Throughput Acceleration (`v1.1.0`):** Add Linux kTLS (`setsockopt(SOL_TLS, TLS_TX/TLS_RX)` via `net.tcp_set_ktls`) and/or native x86-64 AES-NI/PCLMULQDQ & ARM64 Crypto codegen in `plates/native/` so `ext/tls` saturates 8+ Gbit/s TLS workloads (such as HttpArena `8gbit`, `json-tls`, and `static-h2`) with competitive CPU efficiency.
- **Server-Side UDP Sockets & Pure-Terrane QUIC / HTTP/3 (`v1.1.0`):** Add server-side UDP host ops (`net.udp_bind`, `net.udp_recvfrom`, `net.udp_sendto`, `SO_REUSEPORT`, batched `recvmmsg`/`sendmmsg`, and UDP GSO) in `plates/native/` + `std/net/udp`, enabling a pure-Terrane QUIC (RFC 9000) + QPACK + HTTP/3 stack (`ext/quic` / `ext/http`, unlocking HttpArena `baseline-h3` and `static-h3`).

## Later — Post-1.0 Ecosystem & Launch Media

- **Bitumen — Pure-Terrane Client-Side Wasm SPA Framework (`ext/bitumen` on `ext/browser` + Tarmac `views/*`):**
  - Build **Bitumen**, a zero-Node, Z3-verified client-side SPA plate (`Only: alloc, dom`) layered cleanly on `ext/browser/{bridge,dom,ux,net,storage}` and **Tarmac** compile-time `views/*` templates: Elm/TEA-style Z3-provable `update(state, msg) -> state` transitions, keyed DOM patching, History API client-side routing, and deterministic `std/sim` session replay for offline-first and rich client apps alongside **Pave** and **Slipform**.

- **1.0 Launch Media:**
  - Publish a concise technical launch post + 90-second launch trailer video (live Z3 proof & counterexample, 17 KB `FROM scratch` OCI image, and Pave/Weir highlights) for Show HN, Lobste.rs, and `r/ProgrammingLanguages`.
