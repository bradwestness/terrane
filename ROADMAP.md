# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Idiomatic Project Scaffolding (`terrane init`) & Discoverable `std` Catalog (`terrane std list` / MCP `terrane_std_catalog`):**
   - Add `terrane init [name] [--lib | --workspace]` (implemented in self-hosted `cli.wasm`) to scaffold convention-over-configuration Terrane repos: `_plate.trn.md`, `main.trn.md`, `.trn/main.trn`, `.gitattributes` (`linguist-generated=true` for `**/.trn/**/*.trn` and `**/.trn/**/*.wasm`), `.gitignore`, `.editorconfig`, `.github/workflows/ci.yml` (`terrane verify`), `.mcp.json`, and a Terrane-tailored `AGENTS.md` encoding the spec-first workflow, `std` library catalog, and verification oracle loop.
   - Add `terrane std list` and an MCP `terrane_std_catalog` tool so coding agents can query verified `std/` modules, exported signatures, and required capabilities without scanning disk or re-implementing standard data structures.
2. **Feature-Level Service Specs, HTTP APIs & Compile-Time DI (North Star Track):**
   Elevate `.trn.md` from low-level module specs into human-readable, mechanically verified service & domain feature descriptions where host capabilities (`db`, `http`, `fs`, `clock`, `rng`) act as automatic infrastructure DI and spec-only Plates act as zero-overhead domain DI:
   - **`std/json`:** Verified zero-dependency JSON parser and serializer in `plates/std/` for typed HTTP/API payloads.
   - **`std/http/server` & `terrane serve <plate>`:** Inbound `## Routes` + typed HTTP request/response handlers hosted behind a real capability-confined HTTP server in production and deterministic virtual routing during `terrane verify`.
   - **Stateful `#### Scenario:` fixtures:** Declarative `Given db[...]` / `Given http ...` / `Given fs[...]` setup and post-state assertions in `.trn.md` backed directly by the existing deterministic `SimDb`, `SimHttp`, and `SimFs` engines (zero mock classes or glue code).
   - **Spec-only Interface Plates (`## Bindings`):** Allow high-level feature Plates to depend on contract-only `.trn.md` interfaces (e.g., `payments/gateway`) that Z3 verifies modularly, with concrete implementations wired in the top-level `_plate.trn.md` (`payments/gateway = payments/stripe`) at link/component-composition time.
   - **OpenAPI 3.1 & JSON Schema export (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `## Routes` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Open Verified-Markdown Spec Standard (Core + Extension Profiles):** Extract the language-agnostic `.trn.md` format (WIT-aligned types, `## Permissions`, `## Dependencies`, `## Topology`, `## Invariants`, `## Behavior`, Markdown tables, Mermaid FSM/sequence diagrams, `#### Fuzz`, and stateful `#### Scenario:` fixtures) into a standalone versioned open standard with three conformance levels (L1: executable examples/diagrams/docs, L2: fuzz/chaos/runtime contracts, L3: formal SMT proofs & capability confinement) and a portable `spec_parser.wasm` reference parser—keeping Wasm/Terrane directives (`## Limits`: `Wasm size`, `Memory`, `Fuel`, `Overflow`) and `## Routes` as clean opt-in extension profiles.
- **Release-Mode Performance & Native-Class Codegen:**
  - **Debug vs. Release build/run modes (`--release`):** Keep per-instruction fuel metering ON in verify/debug/DST modes (for exact `- Fuel:` budgets), and turn fuel OFF in `--release` AOT builds (`OptLevel::Speed`, with optional Wasmtime epoch interruption for low-overhead runaway protection).
  - **Self-hosted IR optimizer pass:** Inline small pure helpers, hoist packed `(ptr << 32) | len` handle base pointers out of loops, and constant-fold pure expressions.
  - **Optional LLVM IR / Wasm SIMD128 backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **Plate Component-Model composition, typed WIT ABI & OCI distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
