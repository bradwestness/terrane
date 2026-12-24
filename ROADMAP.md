# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental** (`0.x`). All five post-audit hardening phases (fail-closed verification, SMT/type soundness, HTTP/memory/TLS/packaging security, VerifiedMark `0.5` spec-strength, and native performance & benchmark hygiene) plus capability-gated C FFI (`plates/ffi/*`) and the cross-platform Host Telemetry Tray sample (`examples/host_telemetry`) are now shipped.

## Next — Benchmarks & 1.0 Launch
- **External Web Benchmark Submissions (`HttpArena` & `the-benchmarker/web-frameworks`):** Post-1.0 (after Phase 5 hardening), publish versioned GHCR toolchain images and submit reproducible, pinned Docker entries to `http-arena/HttpArena` (HTTP/1.1, JSON, compression, upload, DB, and mixed profiles) and `the-benchmarker/web-frameworks` (v2 contract).
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, unsigned integer types, debugger/profiler/coverage tooling, and a package registry.
