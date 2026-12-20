# Roadmap

Forward-looking priorities for **Terrane** — now **100% self-hosted (`0` LOC Rust)** across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work (including `v0.7.0`, `24/24` CLI + `9/9` MCP bare-metal parity, capability-scoped tool sub-binaries, ergonomic `~/.terrane/` installs & atomic `terrane upgrade`, per-Plate `.trno` & BLAKE3 proof caching, parallel Plate-DAG CI, and the full `13,425 -> 0` LOC Rust cutover) lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):**
   - Execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH` or bundled in `toolchains/<ver>/bin/`.
2. **Optional LLVM IR / Wasm SIMD128 Backend:**
   - Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Next

- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities (TLS, keep-alive, chunked transfer, streaming bodies) in pure Terrane.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.

## Later

- **Native Incremental Linking & Parallel Multi-Core Plate Builds:** Parallelize independent Plate verification and `.trno` compilation across host CPU cores directly inside `terrane-build` and `terrane-verify`.
