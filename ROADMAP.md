# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Streaming Near-Native Wasm-to-Native AOT Compiler (`plates/runtime/wasm_aot`, `plates/native/*`):**
   - **Phase 2 (Wasm-to-SSA Hardware Register Allocation & Inline Pinned Linear Memory):** Promote hot locals and typed virtual operand stacks into hardware CPU registers across basic blocks/loops, and pin `(mem_base, mem_len)` in dedicated registers for inline 3-instruction bounds-checked native loads/stores.
   - **Phase 3 (Hardware SSE2 / ARM64 FP & Native Benchmark Suite):** Lower IEEE-754 `f32`/`f64` directly to hardware SSE2 (`xmm`) and ARM64 FP (`s`/`d`) instructions with exact Wasm NaN/truncation semantics and cross-platform native-speed benchmarks.
2. **Optional LLVM IR / Wasm SIMD128 Backend:**
   - Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to achieve full auto-vectorization (`-O3`) on CPU-bound kernels.
3. **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):**
   - Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities (TLS, keep-alive, chunked transfer, streaming bodies) in pure Terrane.

## Next

- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.

## Later

- **Native Incremental Linking & Parallel Multi-Core Plate Builds:** Parallelize multi-Plate dependency builds (`terrane build --all`) and `.trno` compilation directly inside `terrane-build` (multi-core `terrane verify`/`test` `-j`/`--jobs` and batched `(reset)` Z3 proving are now shipped).
