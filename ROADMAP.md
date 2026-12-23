# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental**. New feature work is paused while we execute a five-phase verification soundness, security, spec-strength, and performance hardening sequence based on an independent adversarial audit.

## Now — Phase 5: Native Performance & Credible Benchmarks

1. **Land & port the 3-part prototype optimization patch (Z3-verified & cross-arch):** Fix `15_regalloc.trn` pre-loop scan order, add wide word loads/stores to `copy_bytes`/`alloc_zero` (ARM64 + x86-64), and switch `wasm_aot` `br_table` dispatch to binary search / real jump tables (ARM64 + x86-64).
2. **Compiler codegen improvements:** Run `ir_opt` on native builds and expand the register allocator beyond 3 (x86-64) / 6 (ARM64) pinned registers.
3. **HTTP, I/O & storage throughput:** Fix macOS multi-core connection balancing (`SO_REUSEPORT`), rework `--uring` (provided buffers, multishot recv, registered files, zero extra copies), pre-render static response headers + single-pass/SIMD header parsing, replace full-file reload/rewrite in file-backed SQLite with positional page I/O, and make `ext/postgres` non-blocking & pipelined.
4. **Benchmark hygiene:** Update the harness to separate-core `wrk` with microsecond latency and relabel results as TFB-inspired embedded-SQLite loopback (TechEmpower FrameworkBenchmarks was archived in March 2026).

## Later — Agentic Training, Build Scale & Ecosystem

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
- **Browser Wasm Lowering — Phase 1 (`js.*` Handle Micro-Kernel):** Replace the monolithic ~20 KB JS bridges (`BRIDGE_SRC` + `DEVICE_BRIDGE_JS`) and pipe/base64 string marshaling with a minimal ~700 B generic JS handle micro-kernel (`js.get`/`js.set`/`js.call`/`js.new`/`js.then`/`js.on`/`js.drop` + direct raw `bytes` transfer, paving the way for Wasm `externref`), moving `ext/browser/{dom,device}` (WebRTC, Media, WebSocket, Files, Clipboard, Notifications, Pave OOB/SSE) into pure Z3-verified Terrane compiled directly to `.wasm`.
- **Browser Wasm Lowering — Phase 2 (Compile-Time `client/` + `@wasm` Bundling):** Build on the micro-kernel so Plates can declare `client/<name>.trn.v.md` browser-targeted modules that are auto-compiled during `terrane build`, content-fingerprinted, and mounted via a single `@wasm(...)` directive in Pave views emitting an immutable, CSP-friendly `WebAssembly.instantiateStreaming` boot module with zero inline `<script>` ceremony.
- **External Web Benchmark Submissions (`HttpArena` & `the-benchmarker/web-frameworks`):** Post-1.0 (after Phase 5 hardening), publish versioned GHCR toolchain images and submit reproducible, pinned Docker entries to `http-arena/HttpArena` (HTTP/1.1, JSON, compression, upload, DB, and mixed profiles) and `the-benchmarker/web-frameworks` (v2 contract).
- **Public 1.0 Language Launch & Ecosystem Readiness:** Ship a `tree-sitter` grammar, VS Code highlighting/LSP extension, and `github-linguist` PR for `.trn`/`.trn.v.md`; add live Z3 counterexample examples to the browser playground alongside a clear 1.0 stability/non-goals doc; prepare a technical launch post, short demo video, and community home (GitHub Discussions) for Show HN / Lobste.rs / `r/ProgrammingLanguages`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, C FFI, unsigned integer types, debugger/profiler/coverage tooling, and a package registry.
