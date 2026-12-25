# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene), the Performance "Pit of Success" series (slice-native `std/`/`ext/`, `ext/http/app`, Phase 3 compiler/runtime speedups, zero-copy headers, opt-in Brotli, and slice-native `terrane gen` codecs), capability-gated C FFI (`plates/ffi/*`), and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Now — Pave Web Framework Parity & Benchmarks
- **Template Layouts, Partials & Live Real-Time:** Add compile-time `@extends`/`@slot`/`@include` (and optional `@each`) to `cli/plate/view_synth` + strict CSP nonce helpers, add SSE/WebSocket upgrade hooks + in-process topic PubSub (`ext/pave/pubsub`) to `ext/http/app`, built-in `/healthz`/`/readyz`/`/metrics` mounts, and an in-process `ext/pave/testing` controller test harness.
- **Upstream Web Benchmark PR Submissions (`HttpArena` & `the-benchmarker/web-frameworks`):** Cut the next tagged release (publishing multi-arch `ghcr.io/bradwestness/terrane` images) and open upstream PRs submitting `benchmarks/httparena/` to `http-arena/HttpArena` and `benchmarks/web_frameworks/` to `the-benchmarker/web-frameworks`.

## Later — 1.0 Launch & Ecosystem
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, unsigned integer types, DWARF source-line debugger/coverage tooling, durable background job queues, and a package registry.
