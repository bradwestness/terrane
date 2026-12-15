# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Retire remaining `terrane-spec` verification logic (`17.5k` → `< 5k` Stage-0 Rust lines):** Move `## Constants` substitution (`markdown_cases.rs`), FSM/Sequence/Topology verification planning (`mermaid_verify*.rs`), and algebraic property evaluation (`property_exec.rs`) into `plates/compiler/`, reducing `terrane-spec` to a thin Wasmtime `run_wasm_typed` + filesystem discovery harness.
2. **Executable Plates & Convention Entrypoints (`main.trn.md` / `## Entrypoint`):** Promote standalone Plates from library bundles to runnable capability-confined executables:
   - By convention, a Plate with `main.trn.md` exporting `main` (or an explicit `## Entrypoint` in `_plate.trn.md`) is executable, with `_plate.trn.md` `## Permissions` directly defining its runtime sandbox.
   - Add zero-flag `terrane run [plate] [-- args...]` and `terrane build [plate]` alongside `terrane verify` / `terrane doc`, working identically for both multi-Plate workspaces (`plates/<name>/`) and single-Plate root repos (`_plate.trn.md` + `main.trn.md` + `.trn/`).
3. **Self-Hosted CLI & MCP Server (`plates/cli/`) + Thin Native Host Kernel (~1–2k lines of Rust):**
   - Implement CLI argument routing, single-root Plate/workspace walking, bootstrap orchestration, and the JSON-RPC 2.0 MCP compiler oracle server as a standalone executable Plate (`plates/cli/`, built on `std/io`, `std/fs`, `std/alloc`, and `plates/compiler`).
   - Collapse all five `crates/` into a single minimal safe-Rust host kernel (Wasmtime + OS capability hooks `io`/`fs`/`http`/`net`/`proc` + Z3 solver bridge) whose `main()` boots `plates/cli/.trn/bootstrap/terrane.wasm` and forwards `argv`.

## Next
- **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.
- **Plate Component-Model composition, typed WIT ABI & OCI distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
