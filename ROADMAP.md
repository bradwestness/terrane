# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Real Outbound Networking (`net.tcp_connect` + Native HTTP/1.1 Client, Host-Backed TLS):**
   - Wire `net.tcp_connect` (and DNS resolution) across all 4 native backends and back `std/http/client` with a real HTTP/1.1 client (keep-alive, chunked responses, retries/backoff) plus a capability-confined host/OS TLS boundary for outbound HTTPS (without reimplementing TLS crypto from scratch).
2. **Lock-Free Zero-Copy Async Storage Pipeline (`std/fs/log_arena`, `O_DIRECT`/`fallocate`/`pwritev`, Linux `io_uring`, OS Threads & Atomics):**
   - **Phase 1 (`std/fs/log_arena`):** Z3-verified 4 KB-aligned frame coalescing arena, block-boundary padding, integrity checksums, and hole-tolerant crash-recovery watermark scanner.
   - **Phase 2 (Direct Positional/Vectored I/O):** 4 KB-aligned allocation plus `fs.open_direct`, `fs.fallocate`, `fs.pwritev`, `fs.pread`, and `fs.fdatasync` across Linux (`O_DIRECT`/`fallocate`/`pwritev2`), macOS (`F_NOCACHE`/`F_PREALLOCATE`), and Windows (`FILE_FLAG_NO_BUFFERING`/`WriteFileGather`).
   - **Phase 3 (Linux `io_uring`):** Pure-Terrane raw-syscall `io_uring_setup`/`io_uring_register` (`IORING_REGISTER_BUFFERS` zero-copy DMA)/`io_uring_enter` (`IORING_OP_WRITE_FIXED`/`WRITEV`) with automatic `pwritev` fallback on non-Linux/restricted kernels.
   - **Phase 4 (OS Threads & Hardware Atomics):** Native `atomic.fetch_add` (`lock xadd`/`ldaddal`), `atomic.cas`, thread-local bump arenas, timer-driven tail-latency flusher, and a multi-writer WAL benchmark example.

## Next

- **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later

- **Concurrent / Non-Blocking Native I/O & Graceful Shutdown:** Add `poll()` / non-blocking sockets (or OS threads) and `SIGINT`/`SIGTERM` handling for multi-connection native servers.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
