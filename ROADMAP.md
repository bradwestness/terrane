# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **OCI Plate Distribution (`ghcr.io` / `wkg`) & Zero-Install WASI `z3.wasm` Fallback:** Pull and push BLAKE3-pinned standalone `.trn.v.md` + `.wasm` Component Plates via standard OCI Distribution Spec v1.1 registries (`terrane plate pull` / `push`, `oci://` pins in `## Dependencies`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Next
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **High-Throughput `terrane serve --release` Pooling Allocator:** Enable Wasmtime's pooling instance allocator for `terrane serve --release` to eliminate per-request linear-memory mapping overhead while preserving strict per-request isolation.

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
