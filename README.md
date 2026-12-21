# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **VerifiedMark specifications (`.trn.v.md`)** declaring capabilities, contracts, resource limits, and executable examples/diagrams. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + runtime export guards + deterministic WebAssembly verification** let you ship bare-metal code without code-reviewing the implementation.

Read the monograph and try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined WebAssembly modules docking into a minimal host kernel.

## Quick Example

Humans write and review readable VerifiedMark specs like [`examples/greeter/main.trn.v.md`](https://github.com/bradwestness/terrane/blob/main/examples/greeter/main.trn.v.md)—never raw `.trn` S-expressions:

````markdown
# greeter/main

Standalone CLI greeter supporting TTY-aware interactive prompts & ANSI styling via `std/io/term`
when no `NAME` argument is supplied, flags (`--help`, `--version`, `--loud`/`-l`), options
(`--greeting`/`-g`, `--count`/`-n`), `--` end-of-options, and unknown-flag validation.

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Parses CLI arguments `args`, prompts interactively on a live TTY when no `NAME` is passed
(defaulting to `"Terrane"` when piped), prints the formatted greeting, and returns `0` (or `2` on invalid flags).

- Returns `result == 0 or result == 2`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| b"-g\x00Hi\x00--loud\x00Alice" | 0 | "HI, ALICE!\n" |
| "--bogus" | 2 | "" |
````

An AI coding agent writes the verified implementation inside the Plate's hidden `.trn/` subfolder (`examples/greeter/.trn/main.trn`, collapsed in PR diffs via `linguist-generated=true`), while `examples/greeter/_plate.trn.v.md` enforces its capability sandbox (``Only: `alloc, io` ``). Running `terrane verify examples/greeter` proves the contract in Z3 and checks every example; `terrane build examples/greeter --native -o /tmp/greeter` compiles it into a standalone, zero-dependency interactive CLI executable.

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
terrane upgrade --version 0.9.0
terrane upgrade --rollback
```

## Quick Start

Requires only [`z3`](https://github.com/Z3Prover/z3) (or install with `TERRANE_WITH_Z3=1`) for `prove`/`verify`.

```bash
# Bootstrap all 5 self-hosted native binaries from source (Stage 0 vN-1 -> Stage 1 == Stage 2)
./scripts/bootstrap-stage0.sh
export PATH="$PWD/.terrane/bootstrap/bin:$PATH"

# Run, hot-reload, or build an executable Plate, or execute any Wasm 1.0, WASI Preview 1, or Component `.wasm` natively
terrane run examples/greeter
terrane run examples/greeter -- Alice
terrane dev examples/weather -- serve --dev --port 8080
terrane build examples/greeter --native -o /tmp/greeter
terrane build examples/greeter -o /tmp/greeter.wasm && terrane run /tmp/greeter.wasm -- Wasm
terrane build examples/greeter --component -o /tmp/greeter.comp.wasm && terrane run /tmp/greeter.comp.wasm -- Component
terrane build /tmp/greeter.wasm --native -o /tmp/greeter-aot && /tmp/greeter-aot NativeAOT
terrane run app.wasm --aot --fn compute --args 10,20 --fs-root ./sandbox --fs-read-only --json

# Verify a single spec, a Plate directory, or run all Plate & example test suites
terrane verify examples/snippets/ring_math.trn.v.md
terrane verify plates/std/core
terrane test plates examples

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
| [`plates/`](https://github.com/bradwestness/terrane/tree/main/plates) | Self-contained Terrane Plates (`plates/std/` — **44** stdlib Terranes across **14** sub-plates; `plates/ext/` — first-party Z3-verified extensions: `ext/pave` (the **Pave** MVC / hypermedia web framework), `ext/brotli`, `ext/resilience`, `ext/http/{middleware,client,server}`, `ext/cli`, `ext/storage`; `plates/compiler/` — **12 / 12** self-hosted compiler & optimizer passes + `475 KB` bit-exact fixed-point `.wasm` fallback seeds in `plates/compiler/.trn/bootstrap/`; `plates/native/` — target-isolated ARM64 Mach-O, Linux x86-64/ARM64 ELF64, and Windows x86-64 PE64 backends; `plates/runtime/` — pure-Terrane Wasm 1.0/WASI/Component interpreter + Streaming Near-Native Wasm-to-Native AOT compiler with hardware SSE2/ARM64 FP; `plates/cli/` — reusable CLI/MCP library Plates + `cli.wasm` seed; `plates/tools/` — five capability-scoped native binaries: `terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`). Human `.trn.v.md` specs and `_plate.trn.v.md` manifests sit at the top level; verified `.trn` implementations live in each Plate's local `.trn/` subfolder (`linguist-generated=true`) |
| [`examples/`](https://github.com/bradwestness/terrane/tree/main/examples) | Standalone sample projects (`examples/greeter/`, `examples/todo/`, `examples/weather/`, `examples/orders_api/`, `examples/payments/`, `examples/wal_bench/`, and `examples/snippets/`) runnable directly via `terrane run` and `terrane build --native` |
| [`scripts/`](https://github.com/bradwestness/terrane/tree/main/scripts) | Pinned-release self-hosted Stage-0 bootstrap (`bootstrap-stage0.sh` / `bootstrap-stage0.ps1` + `stage0-toolchain.lock`), standalone cross-platform CLI & MCP integration test suite (`test-native-cli.py`), Wasm AOT native benchmark suite (`bench-wasm-aot.py`), Plate-DAG CI scope planner (`affected-plates.py`), and Wasm playground site builder (`build-site.sh`) |

## Documentation

| Resource | Covers |
| :--- | :--- |
| [terrane.westness.cc](https://terrane.westness.cc) | Encyclopedia overview & live in-browser WebAssembly + `z3.wasm` workbench |
| [API Reference](https://terrane.westness.cc/api/) | Generated static HTML API documentation for all Plates and modules |
| [Terrane Language Reference (`.trn`)](https://github.com/bradwestness/terrane/wiki/Language-Reference) | Complete `.trn` SSA/ANF syntax, type system, ownership modes, `arena_scope`, host ops, BLAKE3 semantic graph, native targets, and diagnostic codes |
| [Human Spec Format (`.trn.v.md`)](https://github.com/bradwestness/terrane/wiki/Spec-Format) | Permissions, limits, contracts, quantifiers, tables, fuzzing, Mermaid diagrams, and `_plate.trn.v.md` ceilings |
| [Terrane VerifiedMark Conformance](https://github.com/bradwestness/terrane/wiki/Spec-Format-Specification) | Implementing [VerifiedMark Core (`verifiedmark-core/0.4`)](https://github.com/bradwestness/verifiedmark) + the canonical [WebAssembly Profile (`verifiedmark-wasm/0.4`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) |
| [Agentic Confidence (5 Pillars)](https://github.com/bradwestness/terrane/wiki/Agentic-Confidence) | Mechanical verification guarantees replacing code-review loops & the `12/12` self-hosted compiler |
| [Modules & Plates](https://github.com/bradwestness/terrane/wiki/Modules-and-Packages) | Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking |
| [Standard Library & Async](https://github.com/bradwestness/terrane/wiki/Standard-Library-and-Async) | Capability-stratified `std` meta-plate (44 Terranes across 14 sub-plates), `std/cli`, `std/io/term`, structured `scope`/`join`/`race`, and DST |
| [Pave Web Framework](https://github.com/bradwestness/terrane/wiki/Pave-Web-Framework) | The paved path for compile-time verified Terrane web apps: `ext/pave`, `views/*.{html,xml,svg}` templates, fingerprinted `## Assets`, HTMX progressive enhancement, and `terrane dev` live reload |
| [Verification, Wasm & Native AOT](https://github.com/bradwestness/terrane/wiki/Verification-and-Wasm) | Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), pure-Terrane Wasm/WASI/Component runtime, Streaming Near-Native Wasm AOT, and 4-platform cross-compilation |
| [MCP Compiler Oracle](https://github.com/bradwestness/terrane/wiki/MCP-Oracle) | Connecting AI coding agents to `terrane mcp` (JSON-RPC 2.0 stdio oracle) |
| [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md) · [CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md) | Forward-looking priorities and full change history |

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
