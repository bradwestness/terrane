# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Plate Component-Model Composition, Typed WIT ABI & OCI Distribution:** Compose pre-verified standalone `.trn.v.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Next
- **Multi-Value Wasm Return ABI for Pure Value Structs:** Lower pure functions returning small value structs directly to WebAssembly multi-value returns so exported value-struct APIs also run with `Only: pure` and zero linear-memory allocation (complementing local SRA in `compiler/ir_opt`).
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **High-Throughput `terrane serve --release` Pooling Allocator:** Enable Wasmtime's pooling instance allocator for `terrane serve --release` to eliminate per-request linear-memory mapping overhead while preserving strict per-request isolation.

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
