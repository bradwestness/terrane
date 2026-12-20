# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Real-World App Primitives (`clock`, `rng`, `fs.rename`, `std/text`, & Durable File-Backed Store):**
   - Wire real wall-clock timestamps (`clock.now`), sleep (`clock.sleep_ms`), OS CSPRNG (`rng.next_i64` / `getrandom` / `arc4random` / `BCryptGenRandom`), and atomic `fs.rename` across all 4 native backends (`x86_64_elf`, `arm64_elf`, `arm64_macho`, `x86_64_pe`).
   - Add ergonomic string/text utilities (`std/text`: `trim`, `split`, `contains`, `starts_with`, `ends_with`, `replace`, URL percent-decoding, ISO-8601 formatting) and a durable, crash-safe file-backed KV/log store with prefix listing in `std/db`.
2. **Standalone Native HTTP/1.1 Server (`std/http/serve`) & Dual-Mode `examples/todo` App:**
   - Build a Z3-verified HTTP/1.1 request parser, response serializer (keep-alive, chunked transfer, headers, static/HTML/JSON helpers), and constant-memory `(arena_scope ...)` serve loop in `plates/std/http/` on top of native `net.tcp_*`.
   - Ship a real, self-contained single-file native `examples/todo` application (shared verified domain logic + durable file store exposed simultaneously as a TTY-styled CLI, live HTMX + Pico CSS web app, and JSON API) and enable standalone `--native` server builds for `examples/orders_api`.
3. **Real Outbound Networking (`net.tcp_connect` + Native HTTP/1.1 Client, Host-Backed TLS):**
   - Wire `net.tcp_connect` (and DNS resolution) across all 4 native backends and back `std/http/client` with a real HTTP/1.1 client (keep-alive, chunked responses, retries/backoff) plus a capability-confined host/OS TLS boundary for outbound HTTPS (without reimplementing TLS crypto from scratch).

## Next

- **Optional LLVM IR Backend (`--target llvm`):** Emit LLVM IR annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata so CPU-bound kernels can opt into LLVM `-O3` auto-vectorization while keeping the zero-dependency native backends as the default.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later

- **Concurrent / Non-Blocking Native I/O & Graceful Shutdown:** Add `poll()` / non-blocking sockets (or OS threads) and `SIGINT`/`SIGTERM` handling for multi-connection native servers.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
