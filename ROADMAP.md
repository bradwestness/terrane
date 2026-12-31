# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane `1.0` is live with frozen core IR, VerifiedMark binding, `std/` API, CLI, and MCP contracts. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now — Pave 1.2.0 QoL Batteries (Web, Desktop & Mobile)
- **Shared Pave Web / Desktop / Mobile Ergonomics (`ext/pave/{components,webview}`, `cli/plate/view_synth`):**
  - Add `<pave-dropdown>` and `<pave-confirm>` Light-DOM Web Components (`ext/pave/components`), plus Desktop/Mobile WebView parity for `pave-confirm`, `pave-debounce`, `pave-indicator`, `webview_swap_{append,prepend,oob}_js`, and `webview_toast_js` (`ext/pave/webview`).
  - Extend Tarmac (`cli/plate/view_synth`) with `@each ... @empty`, loop metadata (`@loop.index`, `@loop.first`, `@loop.last`), and `default(val, fallback)` helpers, and wire `## Models` typed binding into `terrane init --desktop` and `--mobile` starters.
- **Pave Web QoL Batteries (`plates/ext/pave/`):**
  - Add typed path/query extractors (`req_param_int`, `req_query_int_clamped`, `req_query_bool`, `req_query_one_of`) and SQL-safe offset pagination (`ext/pave/{app,page}`).
  - Add hardened file uploads (`ext/pave/uploads`: magic-byte sniffing, size caps, WebP conversion via `ext/image`, content-hashed storage in `PAVE_DATA_DIR`), lightweight SQLite/in-memory background jobs (`ext/pave/jobs`), and a local dev 404/500 `RouteTable` inspector (`ext/pave/dev`).
- **Pave Desktop QoL Batteries (`plates/ffi/pave_desktop/app`):**
  - Expose `open_file`, `alert`, `toast`, `swap_{append,prepend,oob}`, `clipboard_{get,set}`, `open_url`, `keychain_{get,set,delete}`, `set_title`, `focus`, dynamic custom tray menus, persisted window geometry in `PAVE_DATA_DIR`, OS autostart-at-login, and real `SingleInstance` lock + URI/file-open forwarding (`APP_EVENT_OPEN_URI`).
- **Pave Mobile QoL Batteries (`plates/ffi/pave_mobile/`, `terrane dev --mobile`):**
  - Add pure `Only: alloc` navigation stack (`mobile_nav_{push,pop}`), pull-to-refresh (`MOBILE_EVENT_REFRESH`), safe-area/soft-keyboard CSS variables, `mobile_app_toast`/`swap_{append,prepend,oob}`, `CMD_NOTIFY_SCHEDULE`, `CMD_BADGE_SET`, `CMD_PICK_FILE`/`CMD_EXPORT_FILE`, `ffi/pave_mobile/testing` + `ext/pave/dom` test harness, and a live local browser phone-frame simulator (`terrane dev --mobile`).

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
