# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **VerifiedMark specifications (`.trn.v.md`)** declaring capabilities, contracts, resource limits, and executable examples/diagrams. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + runtime export guards + deterministic WebAssembly verification** let you ship bare-metal code without code-reviewing the implementation.

Read the monograph and try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined WebAssembly modules docking into a minimal host kernel.

## Quick Example

Humans write and review readable VerifiedMark specs like [`plates/greeter/main.trn.v.md`](https://github.com/bradwestness/terrane/blob/main/plates/greeter/main.trn.v.md)—never raw `.trn` S-expressions:

````markdown
# greeter/main

Greets the supplied name (or `"Terrane"` when invoked with no arguments) on the console.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Prints `"Hello, <name>!\n"` using the supplied argument (or `"Terrane"` when empty)
and returns exit code `0`.

- Returns `result == 0`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
````

An AI coding agent writes the verified implementation inside the Plate's hidden `.trn/` subfolder (`plates/greeter/.trn/main.trn`, collapsed in PR diffs via `linguist-generated=true`), while `plates/greeter/_plate.trn.v.md` enforces its capability sandbox (``Only: `alloc, io` ``) and resource profile (``Profile: `embedded` ``). Running `terrane verify plates/greeter` proves the contract in Z3, verifies every example in Wasmtime, and emits a **231-byte** `.wasm` binary you can execute immediately with `terrane run -- Alice`.

## Install

Install the versioned zero-Rust native toolchain (`~/.terrane/toolchains/<ver>/bin/*` behind `~/.terrane/bin/terrane`, verified against `SHA256SUMS.txt`):

```bash
# Linux (x86-64 / ARM64) and macOS (ARM64 / x86-64)
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | sh

# Optional: also install a pinned sibling Z3 solver into toolchains/<ver>/bin/z3
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | TERRANE_WITH_Z3=1 sh
```

```powershell
# Windows (x86-64, installs into %LOCALAPPDATA%\terrane)
irm https://raw.githubusercontent.com/bradwestness/terrane/main/install.ps1 | iex
```

Keep your installation up to date (or roll back atomically):

```bash
terrane upgrade --check
terrane upgrade
terrane upgrade --version 0.6.0
terrane upgrade --rollback
```

## Quick Start

Requires Rust 1.97+ (edition 2024) and [`z3`](https://github.com/Z3Prover/z3) on `PATH` for `prove`/`verify`.

```bash
# Run or build an executable Plate (zero flags in single-Plate or multi-Plate workspaces)
cargo run -- run
cargo run -- run -- Alice
cargo run -- build greeter --verify

# Verify a single spec, a Plate directory, or the entire workspace
cargo run -- verify plates/examples/ring_math.trn.v.md
cargo run -- verify plates/compiler
cargo run -- verify

# Inspect or verify a capability-bounded Plate / meta-plate
cargo run -- plate inspect std
cargo run -- plate verify std

# Confirm bit-exact 3-stage self-hosted fixed point across all 12 compiler passes (415 KB)
cargo run --release -- bootstrap --check

# Export a .wit interface or generate searchable static HTML API docs
cargo run -- wit plates/compiler/sexpr_lexer.trn.v.md
cargo run -- doc -o /tmp/terrane-api-docs

# Start the JSON-RPC 2.0 stdio MCP compiler oracle for AI coding agents
cargo run -- mcp
```

See [Getting Started](https://github.com/bradwestness/terrane/wiki/Getting-Started) for the complete CLI walkthrough.

## Architecture

| Component | Role |
| :--- | :--- |
| [`plates/`](https://github.com/bradwestness/terrane/tree/main/plates) | Self-contained Terrane Plates (`plates/std/` — 25 stdlib Terranes; `plates/compiler/` — **12 / 12** self-hosted compiler & optimizer passes + bit-exact fixed-point seeds in `plates/compiler/.trn/bootstrap/`; `plates/native/` — target-isolated ARM64 Mach-O, Linux x86-64/ARM64 ELF64, and Windows x86-64 PE64 backends; `plates/cli/` — reusable CLI/MCP library Plates + `cli.wasm` seed; `plates/tools/` — five capability-scoped zero-Rust native binaries: `terrane` router, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`; `plates/greeter/` & `plates/examples/`). Human `.trn.v.md` specs and `_plate.trn.v.md` manifests sit at the top level; verified `.trn` implementations live in each Plate's local `.trn/` subfolder (`linguist-generated=true`) |
| [`crates/terrane`](https://github.com/bradwestness/terrane/tree/main/crates/terrane) | Single minimal safe-Rust native host kernel (`ir`, `smt`, `wasm`, `spec`, `cli` — 7 external dependencies total): Wasmtime + Cranelift sandbox & host-FS backend, Z3 solver bridge + proof cache, VerifiedMark verification harness, and thin CLI/MCP driver executing `cli.wasm` |

## Documentation

| Resource | Covers |
| :--- | :--- |
| [terrane.westness.cc](https://terrane.westness.cc) | Encyclopedia overview & live in-browser WebAssembly + `z3.wasm` workbench |
| [API Reference](https://terrane.westness.cc/api/) | Generated Rustdoc-style API documentation for all Plates and modules |
| [Human Spec Format (`.trn.v.md`)](https://github.com/bradwestness/terrane/wiki/Spec-Format) | Permissions, limits, contracts, quantifiers, tables, fuzzing, Mermaid diagrams, and `_plate.trn.v.md` ceilings |
| [Terrane VerifiedMark Conformance](https://github.com/bradwestness/terrane/wiki/Spec-Format-Specification) | Implementing [VerifiedMark Core (`verifiedmark-core/0.3`)](https://github.com/bradwestness/verifiedmark) + the canonical [WebAssembly Profile (`verifiedmark-wasm/0.3`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) |
| [Agentic Confidence (5 Pillars)](https://github.com/bradwestness/terrane/wiki/Agentic-Confidence) | Mechanical verification guarantees replacing code-review loops & the `12/12` self-hosted compiler |
| [Modules & Plates](https://github.com/bradwestness/terrane/wiki/Modules-and-Packages) | Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking |
| [Standard Library & Async](https://github.com/bradwestness/terrane/wiki/Standard-Library-and-Async) | Capability-stratified `std` meta-plate, structured `scope`/`join`/`race`, and deterministic simulation |
| [Verification & Wasm AOT](https://github.com/bradwestness/terrane/wiki/Verification-and-Wasm) | Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), runtime export guards, and Wasmtime/Cranelift |
| [Language IR](https://github.com/bradwestness/terrane/wiki/Language-IR) · [MCP Oracle](https://github.com/bradwestness/terrane/wiki/MCP-Oracle) | Agent-facing `.trn` SSA/ANF syntax, ownership modes, and `terrane mcp` tools |
| [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md) · [CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md) | Post-Rust self-hosting trajectory and full change history |

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
