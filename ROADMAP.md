# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **OpenAPI 3.1 & JSON Schema Export (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `## Routes` + `std/json` HTTP API Plates automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.
2. **Release-Mode Performance (`--release` & Self-Hosted IR Optimizer):** Keep per-instruction fuel metering ON in verify/debug/DST modes (for exact `- Fuel:` budgets), turn fuel OFF in `--release` AOT builds (`OptLevel::Speed` + optional Wasmtime epoch interruption), and add a self-hosted IR optimizer pass (inlining small pure helpers, scalarizing small value structs into Wasm locals so pure functions returning small structs do not require `alloc`, hoisting packed `(ptr << 32) | len` handle base pointers out of loops, and constant folding).

## Next
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **Plate Component-Model Composition, Typed WIT ABI & OCI Distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
