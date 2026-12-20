# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **VerifiedMark specifications (`.trn.v.md`)** declaring capabilities, contracts, resource limits, and executable examples/diagrams. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + runtime export guards + deterministic WebAssembly verification** let you ship bare-metal code without code-reviewing the implementation.

Read the monograph and try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined WebAssembly modules docking into a minimal host kernel.

## Quick Example

Humans write and review readable VerifiedMark specs like [`examples/greeter/main.trn.v.md`](https://github.com/bradwestness/terrane/blob/main/examples/greeter/main.trn.v.md)—never raw `.trn` S-expressions:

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

An AI coding agent writes the verified implementation inside the Plate's hidden `.trn/` subfolder (`examples/greeter/.trn/main.trn`, collapsed in PR diffs via `linguist-generated=true`), while `examples/greeter/_plate.trn.v.md` enforces its capability sandbox (``Only: `alloc, io` ``) and resource profile (``Profile: `embedded` ``). Running `terrane verify examples/greeter` proves the contract in Z3, checks every example, and emits a **231-byte** `.wasm` or standalone native executable runnable via `terrane run examples/greeter -- Alice`.

## Install

Install the versioned self-hosted native toolchain (`~/.terrane/toolchains/<ver>/bin/*` behind `~/.terrane/bin/terrane`, verified against `SHA256SUMS.txt`):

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
terrane upgrade --version 0.7.0
terrane upgrade --rollback
```

## Quick Start

Requires only [`z3`](https://github.com/Z3Prover/z3) (or install with `TERRANE_WITH_Z3=1`) for `prove`/`verify`.

```bash
# Bootstrap all 5 self-hosted native binaries from source (Stage 0 vN-1 -> Stage 1 == Stage 2)
./scripts/bootstrap-stage0.sh
export PATH="$PWD/.terrane/bootstrap/bin:$PATH"

# Run or build an executable Plate, or execute any Wasm 1.0, WASI Preview 1, or Component `.wasm` natively
terrane run examples/greeter
terrane run examples/greeter -- Alice
terrane build examples/greeter --native -o /tmp/greeter
terrane build examples/greeter -o /tmp/greeter.wasm && terrane run /tmp/greeter.wasm -- Wasm
terrane build examples/greeter --component -o /tmp/greeter.comp.wasm && terrane run /tmp/greeter.comp.wasm -- Component
terrane build /tmp/greeter.wasm --native -o /tmp/greeter-aot && /tmp/greeter-aot NativeAOT
terrane run app.wasm --aot --fn compute --args 10,20 --fs-root ./sandbox --fs-read-only --json

# Verify a single spec, a Plate directory, or run all 23 Plate test suites
terrane verify examples/snippets/ring_math.trn.v.md
terrane verify plates/std/core
terrane test plates

# Inspect or verify a capability-bounded Plate / meta-plate
terrane plate inspect std
terrane plate verify greeter

# Confirm bit-exact fixed point across all 12 compact .wasm compiler seeds (475 KB)
terrane bootstrap --check

# Export a .wit interface or generate searchable static HTML API docs
terrane wit plates/compiler/sexpr_lexer.trn.v.md
terrane doc plates -o /tmp/terrane-api-docs

# Start the JSON-RPC 2.0 stdio MCP compiler oracle for AI coding agents
terrane mcp
```

See [Getting Started](https://github.com/bradwestness/terrane/wiki/Getting-Started) for the complete CLI walkthrough.

## Architecture

Terrane is **100% self-hosted** across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`):

| Component | Role |
| :--- | :--- |
| [`plates/`](https://github.com/bradwestness/terrane/tree/main/plates) | Self-contained Terrane Plates (`plates/std/` — 25 stdlib Terranes; `plates/compiler/` — **12 / 12** self-hosted compiler & optimizer passes + `475 KB` bit-exact fixed-point `.wasm` fallback seeds in `plates/compiler/.trn/bootstrap/`; `plates/native/` — target-isolated ARM64 Mach-O, Linux x86-64/ARM64 ELF64, and Windows x86-64 PE64 backends; `plates/cli/` — reusable CLI/MCP library Plates + `cli.wasm` seed; `plates/tools/` — five capability-scoped native binaries: `terrane` router, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`; `examples/greeter/`, `examples/orders_api/`, `examples/htmx/`, `examples/snippets/`). Human `.trn.v.md` specs and `_plate.trn.v.md` manifests sit at the top level; verified `.trn` implementations live in each Plate's local `.trn/` subfolder (`linguist-generated=true`) |
| [`scripts/`](https://github.com/bradwestness/terrane/tree/main/scripts) | Pinned-release self-hosted Stage-0 bootstrap (`bootstrap-stage0.sh` / `bootstrap-stage0.ps1` + `stage0-toolchain.lock`), standalone cross-platform CLI & MCP integration test suite (`test-native-cli.py`), Plate-DAG CI scope planner (`affected-plates.py`), and Wasm playground site builder (`build-site.sh`) |

## Documentation

| Resource | Covers |
| :--- | :--- |
| [terrane.westness.cc](https://terrane.westness.cc) | Encyclopedia overview & live in-browser WebAssembly + `z3.wasm` workbench |
| [API Reference](https://terrane.westness.cc/api/) | Generated static HTML API documentation for all Plates and modules |
| [Terrane Language Reference (`.trn`)](https://github.com/bradwestness/terrane/wiki/Language-Reference) | Complete syntax, type system, ownership modes, expressions, `arena_scope`, host ops, native targets, and diagnostic codes |
| [Human Spec Format (`.trn.v.md`)](https://github.com/bradwestness/terrane/wiki/Spec-Format) | Permissions, limits, contracts, quantifiers, tables, fuzzing, Mermaid diagrams, and `_plate.trn.v.md` ceilings |
| [Terrane VerifiedMark Conformance](https://github.com/bradwestness/terrane/wiki/Spec-Format-Specification) | Implementing [VerifiedMark Core (`verifiedmark-core/0.3`)](https://github.com/bradwestness/verifiedmark) + the canonical [WebAssembly Profile (`verifiedmark-wasm/0.3`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) |
| [Agentic Confidence (5 Pillars)](https://github.com/bradwestness/terrane/wiki/Agentic-Confidence) | Mechanical verification guarantees replacing code-review loops & the `12/12` self-hosted compiler |
| [Modules & Plates](https://github.com/bradwestness/terrane/wiki/Modules-and-Packages) | Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking |
| [Standard Library & Async](https://github.com/bradwestness/terrane/wiki/Standard-Library-and-Async) | Capability-stratified `std` meta-plate, structured `scope`/`join`/`race`, and deterministic simulation |
| [Verification & Native AOT](https://github.com/bradwestness/terrane/wiki/Verification-and-Wasm) | Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), runtime export guards, WebAssembly Components, and direct native AOT |
| [Language IR](https://github.com/bradwestness/terrane/wiki/Language-IR) · [MCP Oracle](https://github.com/bradwestness/terrane/wiki/MCP-Oracle) | Agent-facing `.trn` SSA/ANF overview and `terrane mcp` tools |
| [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md) · [CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md) | Forward-looking priorities and full change history |

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
