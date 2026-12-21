# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Native Codegen Optimizer (Register Allocation, Static `.rodata` String Descriptors & Leaf Inlining):** Pin hot loop locals in callee-saved registers (`plates/native/common/{x64_isa,a64_isa}`), emit immutable 16-byte `{len, ptr}` string-literal descriptors statically in `.rodata` (zero arena allocations per literal evaluation), and inline small leaf helpers across both Terrane IR and streaming Wasm-AOT for 2×–4× language-wide throughput gains.
2. **OpenTelemetry & Pave Observability (`plates/ext/otel/`):** Add an opt-in, capability-tiered observability plate keeping one-way layering (`ext/otel -> ext/http, ext/pave`, zero cost when unused): W3C Trace Context (`traceparent`/`tracestate`) propagation, spans/counters/histograms, browser `Server-Timing` headers, zero-network Prometheus/OpenMetrics `/metrics` exposition (`Only: alloc`), OTLP/HTTP JSON (`v1/traces`, `v1/metrics`, `v1/logs` with optional gzip compression), and Pave/`ext/http` request + `ext/sqlite` query instrumentation seams.
3. **High-Concurrency Event Loop (`epoll` / `kqueue` / Socket `io_uring`):** Add `O(ready)` readiness multiplexing (`epoll` on Linux, `kqueue` on macOS, plus optional Linux `io_uring` multishot `accept`/`recv`/`send`) and length-bounded `net.tcp_write_slice` to `std/http/serve` and `ext/http/server` so servers scale cleanly to 10,000+ concurrent connections without per-tick `pollfd` array rebuilds.
4. **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.

## Next

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
