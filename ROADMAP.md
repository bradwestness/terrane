# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Idiomatic Project Scaffolding (`terrane init`) & Discoverable `std` Catalog (`terrane std list` / MCP `terrane_std_catalog`):**
   - Add `terrane init [name] [--lib | --workspace]` (implemented in self-hosted `cli.wasm`) to scaffold convention-over-configuration Terrane repos: `_plate.trn.md`, `main.trn.md`, `.trn/main.trn`, `.gitattributes` (`linguist-generated=true` for `**/.trn/**/*.trn` and `**/.trn/**/*.wasm`), `.gitignore`, `.editorconfig`, `.github/workflows/ci.yml` (`terrane verify`), `.mcp.json`, and a Terrane-tailored `AGENTS.md` encoding the spec-first workflow, `std` library catalog, and verification oracle loop.
   - Add `terrane std list` and an MCP `terrane_std_catalog` tool so coding agents can query verified `std/` modules, exported signatures, and required capabilities without scanning disk or re-implementing standard data structures.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Release-Mode Performance & Native-Class Codegen:**
  - **Debug vs. Release build/run modes (`--release`):** Keep per-instruction fuel metering ON in verify/debug/DST modes (for exact `- Fuel:` budgets), and turn fuel OFF in `--release` AOT builds (`OptLevel::Speed`, with optional Wasmtime epoch interruption for low-overhead runaway protection).
  - **Self-hosted IR optimizer pass:** Inline small pure helpers, hoist packed `(ptr << 32) | len` handle base pointers out of loops, and constant-fold pure expressions.
  - **Optional LLVM IR / Wasm SIMD128 backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **Plate Component-Model composition, typed WIT ABI & OCI distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
