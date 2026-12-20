# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Full Polyglot Wasm Conformance & Component Execution (`plates/runtime/wasm` Milestone 2):**
   - Extend the pure-Terrane Wasm runtime with IEEE-754 `f32`/`f64` arithmetic & conversions, full WASI Preview 1 filesystem syscalls (`path_open`, `fd_seek`, `fd_readdir`, preopened directory mapping), and Component Model Canonical ABI execution (`terrane run composed.comp.wasm`).
2. **Wasm-to-Native AOT Compiler & `--z3 wasm` Solver Fallback (`plates/runtime/wasm_aot` Milestone 3):**
   - Compile arbitrary polyglot Wasm modules directly through `plates/native/{x64_isa,a64_isa}` to native `x86_64`/`aarch64` machine code across Linux, macOS, and Windows, and enable `--z3 wasm` to execute a WASI-compiled `z3.wasm` SMT solver natively without requiring a native `z3` binary on `PATH`.
3. **Optional LLVM IR / Wasm SIMD128 Backend:**
   - Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to achieve full auto-vectorization (`-O3`) on CPU-bound kernels.

## Next

- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities (TLS, keep-alive, chunked transfer, streaming bodies) in pure Terrane.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.

## Later

- **Native Incremental Linking & Parallel Multi-Core Plate Builds:** Parallelize multi-Plate dependency builds (`terrane build --all`) and `.trno` compilation directly inside `terrane-build` (multi-core `terrane verify`/`test` `-j`/`--jobs` and batched `(reset)` Z3 proving are now shipped).
