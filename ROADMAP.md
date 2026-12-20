# Roadmap

Forward-looking priorities for **Terrane** on the path to **completely self-hosted, zero-Rust, turtles-all-the-way-down** execution across macOS, Linux, and Windows, with componentized monorepo builds and ergonomic install/update flows. Completed work (including `v0.6.0`, `24/24` CLI + `9/9` MCP bare-metal parity, capability-scoped tool sub-binaries, ergonomic `~/.terrane/` versioned installs & atomic `terrane upgrade`, per-Plate `.trno` & BLAKE3 proof caching + parallel Plate-DAG CI, and Stage-0 Rust burn-down to `13,425` LOC / `35` files) lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Full Zero-Rust Cutover (`13,425 -> 0` LOC Rust):**
   - Switch Stage-0 bootstrap to download the previous pinned GitHub Release toolchain (`terrane vN-1` builds `Stage 1`, `Stage 1` builds `Stage 2`, `cmp` verifies all 5 binaries bit-for-bit), retaining the compact `.wasm` compiler seeds as the architecture-neutral fallback for bringing up new CPU/OS targets.
   - Migrate remaining CLI integration tests onto native binaries and retire `crates/terrane/` (`0` LOC Rust).

## Next

- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH` or bundled in `toolchains/<ver>/bin/`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later

- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities in pure Terrane once the core zero-Rust cutover is complete.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
