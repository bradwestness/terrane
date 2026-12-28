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

- **1.0 Stability Freeze, Non-Goals & Compatibility Ratchet (`docs/Compatibility-Policy.md`, `plates/std/`):**
  - Audit and freeze the core `.trn` IR syntax/opcodes, VerifiedMark `1.0` `.trn.v.md` profile, CLI exit codes and `--json` diagnostic/report schemas (`E0001`–`E05xx`), MCP tool schemas, and `std/` public function signatures (`std/{core,alloc,io,fs,net,http,json,html,crypto,compress,time,db,async,sim,proto,toml,xml,cel,math,text,proc,cli}`).
  - Add an automated CI compatibility ratchet checking `std/` exported signatures and CLI `--json` schemas against a frozen `1.0` baseline so breaking changes fail CI immediately.
  - Refresh `docs/Compatibility-Policy.md` with an explicit **1.0 Stability Guarantees & Intentional Non-Goals** section (documenting monomorphic `.trn` IR, Wasm-aligned signed/unsigned ops, registry-free OCI/BLAKE3 Plate distribution, and the exact TCB + experimental cryptography boundaries).
- **Editor & GitHub Ecosystem (`tree-sitter-terrane`, VS Code / Open VSX Extension & `github-linguist`):**
  - Publish a `tree-sitter-terrane` grammar (`grammar.js` + `highlights.scm` / `locals.scm` / `indents.scm`) covering `.trn` SSA/ANF S-expressions and `.trn.v.md` VerifiedMark spec blocks for Neovim, Helix, Zed, and GitHub highlighting.
  - Package and publish a thin VS Code / Open VSX extension (`terrane-vscode`) bundling syntax highlighting for `.trn`, `.trn.v.md`, and Pave `views/*.html` while auto-wiring `terrane lsp` (diagnostics, hover, go-to-definition, completions) and `terrane mcp`.
  - Submit an upstream `github-linguist` PR registering `.trn` and `.trn.v.md` (preserving `**/.trn/**/*.trn linguist-generated=true` as the default PR diff-collapse convention).
- **Interactive Browser Playground 1.0 Showcase (`site/playground.js`):**
  - Add curated **live Z3 counterexample** demos (showing a subtle contract bug, the concrete Z3 counterexample assignment, and a one-click fix), capability-confinement demos (`Only: pure` attempting `fs`), and side-by-side `.trn.v.md` + `.trn` editing.
  - Add shareable URL permalinks (`#code=...` DEFLATE-encoded state) so readers can reproduce, break, and prove Terrane snippets directly in the browser with zero install.
- **Pre-1.0 TCB Fuzzing, Supply-Chain Attestations & Security Model (`SECURITY.md`, `.github/workflows/release.yml`):**
  - Expand nightly differential & corpus fuzzing across Wasm vs. all 4 native AOT backends, `ir_opt` Alive2 `QF_BV` translation validation, and untrusted-input parsers (HTTP/2, TLS 1.3, SQLite, JSON/XML/TOML/Proto, ELF/Mach-O/PE, OCI tar).
  - Publish a concise **1.0 TCB & Security Threat Model** in `SECURITY.md` (clearly scoping what `terrane verify` proves vs. runtime/TCB assumptions and documenting the `std/crypto` / `ext/tls` audit status alongside FFI OS-TLS escape hatches).
  - Add SLSA build provenance / GitHub artifact attestations and SHA-256 verification manifests to `.github/workflows/release.yml`.
- **Clean-Room Release & Distribution Gate (`1.0.0-rc.1` -> `1.0.0`):**
  - Run an automated clean-room verification sweep against the installed release binary across all distribution channels (`install.sh` on Linux x86_64/arm64 + macOS arm64, Homebrew `bradwestness/homebrew-tap`, `install.ps1` / Scoop / Winget on Windows x86_64, and `terrane upgrade` / `--rollback`).
  - Verify every `terrane init` template (`default`, `--lib`, `--workspace`, `--web`/`--pave`, `--api`, `--weir`, `--desktop`, `--mobile`) and every reference example (`greeter`, `notes`, `weather`, `ruleflow`, `host_telemetry`, `mobile_notes`, `polyglot`) verifies, tests, runs, and bundles cleanly out-of-the-box with no repo checkout.
- **Public 1.0 Launch, Technical Post & Community Home:**
  - Enable GitHub Discussions (Q&A, Show & Tell, Design RFCs) and polish the first-5-minutes onboarding tour in `README.md` and `docs/Getting-Started.md`.
  - Publish a concise technical launch post + 90-second launch trailer video (live Z3 proof & counterexample, 17 KB `FROM scratch` OCI image, and Pave/Weir highlights) for Show HN, Lobste.rs, and `r/ProgrammingLanguages`.
