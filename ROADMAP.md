# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Thin Native Host Kernel (~1–2k lines of Rust) & Self-Hosted Workspace/Bootstrap Driver:**
   - Extend `plates/cli/` (which already owns CLI argument/flag routing, help/version output, and the full JSON-RPC 2.0 / 8-tool MCP protocol engine in `plates/cli/.trn/bootstrap/cli.wasm` with `clap` retired) with self-hosted Plate/workspace walking, bootstrap orchestration, and CLI report formatting (using `std/fs` + `std/io`).
   - Collapse the remaining `crates/` plumbing into a single minimal safe-Rust host kernel (Wasmtime + OS capability hooks `io`/`fs`/`http`/`net`/`proc` + Z3 solver bridge) whose `main()` boots `plates/cli/.trn/bootstrap/cli.wasm` and forwards `argv`.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-Model composition, typed WIT ABI & OCI distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
