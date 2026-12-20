# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Lock-Free Zero-Copy Async Storage Pipeline (`std/fs/log_arena`, `O_DIRECT`/`fallocate`/`pwritev`, Linux `io_uring`, OS Threads & Atomics):**
   - **Phase 1 (`std/fs/log_arena`):** Z3-verified 4 KB-aligned frame coalescing arena, block-boundary padding, integrity checksums, and hole-tolerant crash-recovery watermark scanner.
   - **Phase 2 (Direct Positional/Vectored I/O):** 4 KB-aligned allocation plus `fs.open_direct`, `fs.fallocate`, `fs.pwritev`, `fs.pread`, and `fs.fdatasync` across Linux (`O_DIRECT`/`fallocate`/`pwritev2`), macOS (`F_NOCACHE`/`F_PREALLOCATE`), and Windows (`FILE_FLAG_NO_BUFFERING`/`WriteFileGather`).
   - **Phase 3 (Linux `io_uring`):** Pure-Terrane raw-syscall `io_uring_setup`/`io_uring_register` (`IORING_REGISTER_BUFFERS` zero-copy DMA)/`io_uring_enter` (`IORING_OP_WRITE_FIXED`/`WRITEV`) with automatic `pwritev` fallback on non-Linux/restricted kernels.
   - **Phase 4 (OS Threads & Hardware Atomics):** Native `atomic.fetch_add` (`lock xadd`/`ldaddal`), `atomic.cas`, thread-local bump arenas, timer-driven tail-latency flusher, and a multi-writer WAL benchmark example.
2. **HTTP Request/Response Compression (`std/compress/*`, `std/http/encoding`) & First-Party Extensions Library (`plates/ext/`):**
   - **Phase 1 (Compression Codecs & HTTP Negotiation):** Z3-verified pure-Terrane `std/compress/{crc32,deflate,gzip}` and `std/compress/zstd`, opt-in `std/compress/brotli` (keeping its 122 KB static dictionary dead-code-stripped unless explicitly imported), plus `std/http/encoding` (`Accept-Encoding` q-value negotiation preferring `zstd > br > gzip > deflate`, `Content-Encoding` framing, `Vary: Accept-Encoding`, and strict Z3-proved decompression-bomb ceilings).
   - **Phase 2 (`plates/ext/` Ergonomic 90% Layer & Pluggable Middleware):** First-party verified Plates built strictly on `std/` with zero compiler magic:
     - `ext/resilience`: Full-jitter exponential backoff (`std/rand` + `std/time/clock`), `Retry-After` parsing, and Z3-verified circuit-breaker / rate-limiter state machines.
     - `ext/http/{middleware,client,server}`: Pluggable, capability-confined middleware/interceptor pipelines for both client and server (opt-in auth/bearer, request/response compression with size thresholds & bomb caps, retry/resilience, CORS, security headers, and structured logging), plus opinionated client config (base URL, default headers, JSON helpers) and per-connection `(arena_scope ...)` server wiring. Slim `std/http/fetch` down to policy-free transport (`connect_http`, `conn_request`, `tls_request`, `request_once`) once retry/redirect policies move into `ext/http/middleware`.
     - `ext/cli` & `ext/storage`: Opinionated subcommand/flag/TTY-error runner and high-level WAL/KV storage wrapper over `std/fs/log_arena` (consolidating `std/db/file_store` into `ext/storage` to avoid split storage layers).

## Next

- **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later

- **Concurrent / Non-Blocking Native I/O & Graceful Shutdown:** Add `poll()` / non-blocking sockets (or OS threads) and `SIGINT`/`SIGTERM` handling for multi-connection native servers.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
