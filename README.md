# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **Executable Markdown specifications (`.trn.md`)** declaring capabilities, contracts, resource limits, and executable examples/diagrams. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + runtime export guards + deterministic WebAssembly verification** let you ship bare-metal code without code-reviewing the implementation.

Read the monograph and try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined WebAssembly modules docking into a minimal host kernel.

## Quick Example

Humans write and review readable Executable Markdown specs like [`plates/greeter/main.trn.md`](https://github.com/bradwestness/terrane/blob/main/plates/greeter/main.trn.md)—never raw `.trn` S-expressions:

````markdown
# greeter/main

Greets the supplied name (or `"Terrane"` when invoked with no arguments) on the console.

## Permissions
- Only: `console`

## Dependencies
- `std` (allow: `console`)

## Behavior

### `main(args: text) -> int`

Prints `"Hello, <name>!\n"` using the supplied argument (or `"Terrane"` when empty)
and returns exit code `0`.

- Guarantees `result == 0`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
````

An AI coding agent writes the verified implementation inside the Plate's hidden `.trn/` subfolder (`plates/greeter/.trn/main.trn`, collapsed in PR diffs via `linguist-generated=true`), while `plates/greeter/_plate.trn.md` enforces its capability sandbox (`Only: console`) and resource profile (`Profile: embedded`). Running `terrane verify plates/greeter` proves the contract in Z3, verifies every example in Wasmtime, and emits a **231-byte** `.wasm` binary you can execute immediately with `terrane run -- Alice`.

## Quick Start

Requires Rust 1.97+ (edition 2024) and [`z3`](https://github.com/Z3Prover/z3) on `PATH` for `prove`/`verify`.

```bash
# Run or build an executable Plate (zero flags in single-Plate or multi-Plate workspaces)
cargo run -- run
cargo run -- run -- Alice
cargo run -- build greeter --verify

# Verify a single spec, a Plate directory, or the entire workspace
cargo run -- verify plates/examples/ring_math.trn.md
cargo run -- verify plates/compiler
cargo run -- verify

# Inspect or verify a capability-bounded Plate / meta-plate
cargo run -- plate inspect std
cargo run -- plate verify std

# Confirm bit-exact 3-stage self-hosted fixed point across all 11 compiler passes (324 KB)
cargo run --release -- bootstrap --check

# Export a .wit interface or generate searchable static HTML API docs
cargo run -- wit plates/compiler/sexpr_lexer.trn.md
cargo run -- doc -o /tmp/terrane-api-docs

# Start the JSON-RPC 2.0 stdio MCP compiler oracle for AI coding agents
cargo run -- mcp
```

See [Getting Started](https://github.com/bradwestness/terrane/wiki/Getting-Started) for the complete CLI walkthrough.

## Architecture

| Component | Role |
| :--- | :--- |
| [`plates/`](https://github.com/bradwestness/terrane/tree/main/plates) | Self-contained Terrane Plates (`plates/std/` — 20 stdlib modules, `855/855` Z3 proofs; `plates/compiler/` — **11 / 11** self-hosted compiler passes + `324 KB` bit-exact fixed-point seeds in `plates/compiler/.trn/bootstrap/`; `plates/examples/`). Human `.trn.md` specs and `_plate.trn.md` manifests sit at the top level; verified `.trn` implementations live in each Plate's local `.trn/` subfolder (`linguist-generated=true`) |
| [`crates/terrane-ir`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-ir) | Lightweight signature metadata, canonical `SExpr` formatting, and BLAKE3 semantic graph store |
| [`crates/terrane-smt`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-smt) | Minimal Z3 subprocess bridge returning structured JSON counterexamples |
| [`crates/terrane-wasm`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-wasm) | Embedded fixed-point `.wasm` seeds, `wasmparser` validation, Cranelift AOT, and deterministic Wasmtime capability sandbox |
| [`crates/terrane-spec`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-spec) | Thin Wasmtime verification harness, Plate linker, `.wit` exporter, and static HTML API doc driver (`terrane doc`) |
| [`crates/terrane-cli`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-cli) | `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server |

## Documentation

| Resource | Covers |
| :--- | :--- |
| [terrane.westness.cc](https://terrane.westness.cc) | Encyclopedia overview & live in-browser WebAssembly + `z3.wasm` workbench |
| [API Reference](https://terrane.westness.cc/api/) | Generated Rustdoc-style API documentation for all Plates and modules |
| [Human Spec Format (`.trn.md`)](https://github.com/bradwestness/terrane/wiki/Spec-Format) | Permissions, limits, contracts, quantifiers, tables, fuzzing, Mermaid diagrams, and `_plate.trn.md` ceilings |
| [Agentic Confidence (5 Pillars)](https://github.com/bradwestness/terrane/wiki/Agentic-Confidence) | Mechanical verification guarantees replacing code-review loops & the `11/11` self-hosted compiler |
| [Modules & Plates](https://github.com/bradwestness/terrane/wiki/Modules-and-Packages) | Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking |
| [Standard Library & Async](https://github.com/bradwestness/terrane/wiki/Standard-Library-and-Async) | Capability-stratified `std` meta-plate, structured `scope`/`join`/`race`, and deterministic simulation |
| [Verification & Wasm AOT](https://github.com/bradwestness/terrane/wiki/Verification-and-Wasm) | Z3 SMT encoding (`int`/`checked`/`bv64` + Array theory), runtime export guards, and Wasmtime/Cranelift |
| [Language IR](https://github.com/bradwestness/terrane/wiki/Language-IR) · [MCP Oracle](https://github.com/bradwestness/terrane/wiki/MCP-Oracle) | Agent-facing `.trn` SSA/ANF syntax, ownership modes, and `terrane mcp` tools |
| [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md) · [CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md) | Post-Rust self-hosting trajectory and full change history |

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
