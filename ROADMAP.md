# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Compile-Time Verified HTML Templates (`views/*.html`):** Compile top-level human-readable `views/*.html` templates in memory into typed, Z3-verified `<plate>/views/<name>` modules (`render(...) -> bytes`) with `@params`, context-aware auto-escaped `{{ var }}` + safe `href`/`src` URL checking, `@raw(var)`, `@if`/`@else`, `@asset(...)`, `@svg(...)`, and compile-time balanced-tag validation—then migrate `examples/weather/` onto `views/*.html`.
2. **Multi-Core HTTP Serving & TechEmpower Framework Benchmarks:** Add `SO_REUSEPORT` / OS worker-thread pooling (and `poll()`/non-blocking I/O + `SIGINT`/`SIGTERM` graceful shutdown) to `std/http/serve` & `ext/http/server` for full concurrent HTTP/1.1 keep-alive + pipelining, and add a reproducible TechEmpower Framework Benchmark suite (`/plaintext`, `/json`, `/db`, `/queries`, `/fortunes`, `/updates`).
3. **Cross-Platform Piped Subprocess Management (`std/proc` + `eff proc`):** Once VerifiedMark [#94](https://github.com/bradwestness/verifiedmark/issues/94) adds the dedicated `proc` capability, separate process spawn/wait/kill from `fs` into `eff proc`, add cross-platform piped `stdin`/`stdout`/`stderr` streaming across all 4 native backends, and switch `terrane-verify`'s `z3` invocations from temp files to pipes.
4. **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.

## Next

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
