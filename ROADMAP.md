# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Verified `std/async` Concurrency & Synchronization Primitives:**
   - Add deterministic, DST-compatible cooperative async building blocks to `plates/std/async/`: `watch` (latest-value broadcast channel), `oneshot` (single-use request/reply channel), `ring_buf` (bounded SPSC ring buffer with backpressure), `once` (lazy one-time initialization cell), and cooperative `semaphore`/`mutex` guards for multi-step `http`/`db`/`fs` transactions across `async.yield` points.
2. **Self-Hosted `cli.wasm` Verify & Bootstrap Orchestrator (`(host smt.solve)` + `(host wasm.exec)`):**
   - Expose minimal `(host smt.solve)` and `(host wasm.exec)` capabilities so `plates/cli/` drives `terrane verify`, `terrane build`, and `terrane bootstrap` directly inside `cli.wasm`, shrinking the Stage-0 Rust host kernel (`crates/terrane/`) down to a minimal Wasmtime + OS/Z3 FFI layer (~1.5–2k lines).
3. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Release-Mode Performance & Native-Class Codegen:**
  - **Debug vs. Release build/run modes (`--release`):** Keep per-instruction fuel metering ON in verify/debug/DST modes (for exact `- Fuel:` budgets), and turn fuel OFF in `--release` AOT builds (`OptLevel::Speed`, with optional Wasmtime epoch interruption for low-overhead runaway protection).
  - **Self-hosted IR optimizer pass & scoped arena checkpoints:** Inline small pure helpers, hoist packed `(ptr << 32) | len` handle base pointers out of loops, constant-fold, and add `(arena_scope ...)` checkpoints to reclaim temporary linear memory with zero GC for long-running services.
  - **Optional LLVM IR / Wasm SIMD128 backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **Plate Component-Model composition, typed WIT ABI & OCI distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
