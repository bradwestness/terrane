# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Application Framework Foundations (`std/toml`, `ext/config`, `ext/log`, `ext/host` — Phase 1):**
   - **`std/toml`:** Pure-`alloc`, verified TOML parser alongside `std/json` for human-editable app configuration.
   - **`ext/config` & Opaque `Secret`:** Layered 12-factor config loader (`defaults < config.toml < .env < ENV < *_FILE / $CREDENTIALS_DIRECTORY < CLI flags`) with fail-fast startup validation and an opaque `Secret` type (always formats as `"[REDACTED]"`, constant-time equality, explicit `secret_expose`, automatic `secret_zeroize` on shutdown, and compile/startup guardrails rejecting hardcoded secret defaults).
   - **`ext/log`:** Level-filtered structured `Logger` with pluggable sinks (`PrettyTty`, `JsonStdout`, `JsonStderr`, `OtlpHttp`, `Memory`, `Multi`) and pure-`alloc` trace-correlated scoped `LogBuf` handles so domain logic logs without `io`/`net` permissions.
   - **`ext/host`:** Z3-verified application lifecycle state machine (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`), unified OS signal & graceful drain handling, built-in `/healthz` & `/readyz` probes (flipping `/readyz` to `503` on `STOPPING`), and per-request `RequestScope` (`req_id`, W3C `TraceCtx`/`Span`, scoped logger, auth principal, middleware & unit-of-work finalization).
2. **Declarative Compile-Time App Wiring (`app.trn.v.md` — Phase 2):** Extend `terrane-build` and `ext/pave` to compile `## Config`, `## Services`, `## Lifecycle`, and `## Routes` manifest sections into zero-reflection verified `.trn` config loaders (Z3-proved bounds), ordered service startup/reverse-order teardown, static routers, and per-route least-privilege capability verification; refactor `examples/pave_notes` and `examples/weather` onto it.
3. **High-Concurrency Event Loop (`epoll` / `kqueue` / Socket `io_uring`):** Add `O(ready)` readiness multiplexing (`epoll` on Linux, `kqueue` on macOS, plus optional Linux `io_uring` multishot `accept`/`recv`/`send`) and length-bounded `net.tcp_write_slice` to `std/http/serve` and `ext/http/server` so servers scale cleanly to 10,000+ concurrent connections without per-tick `pollfd` array rebuilds.
4. **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.

## Next

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
