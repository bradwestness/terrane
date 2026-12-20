# Getting Started

## Install

Install the versioned native toolchain (`~/.terrane/toolchains/<ver>/bin/*` behind `~/.terrane/bin/terrane`, verified against `SHA256SUMS.txt`):

```bash
# Linux (x86-64 / ARM64) and macOS (ARM64)
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | sh

# Optional: also install a pinned sibling Z3 solver into toolchains/<ver>/bin/z3
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | TERRANE_WITH_Z3=1 sh
```

```powershell
# Windows (x86-64, installs into %LOCALAPPDATA%\terrane)
irm https://raw.githubusercontent.com/bradwestness/terrane/main/install.ps1 | iex
```

Or bootstrap directly from source (requires only [`z3`](https://github.com/Z3Prover/z3) on `PATH` for `prove`/`verify`):

```bash
git clone https://github.com/bradwestness/terrane.git
cd terrane
./scripts/bootstrap-stage0.sh
export PATH="$PWD/.terrane/bootstrap/bin:$PATH"
```

## CLI Walkthrough

### 1. Static Type, Ownership & Capability Check

```bash
terrane check examples/snippets/.trn/ring_math.trn
terrane check examples/snippets/.trn/ring_math.trn --json
```

### 2. Formal SMT Verification with Z3

```bash
terrane prove examples/snippets/.trn/arena_sum.trn
```

Proves `alloc >= 0`, loop invariant entry & preservation, static `load`/`store` buffer bounds (`0 <= idx < len`), and function postconditions. Proved verdicts are cached in `.terrane/cache/proofs/` by BLAKE3 hash (bypass with `--no-cache`).

### 3. Verify Against a Human `.trn.v.md` Boundary

Terrane uses **standalone Plates with local `.trn/` folders**: each Plate holds its human `.trn.v.md` specs and `_plate.trn.v.md` manifest at the top level, with checked-in verified agent implementations hidden in `<plate>/.trn/<name>.trn`. You can pass a single spec file, a Plate directory, or run all workspace tests:

```bash
terrane verify examples/snippets/ring_math.trn.v.md
terrane verify examples/snippets/arena_sum.trn.v.md
terrane verify plates/std/core
terrane test plates
```

Runs the full verification pipeline: static check → capability confinement → export signatures → anti-cheat Z3 contract proofs → `.wasm` size budget → deterministic scenarios, seeded fuzz properties, and Report `0.3` JSON evidence (`--json`).

### 4. Export a WebAssembly Component `.wit` World

```bash
terrane wit examples/snippets/arena_sum.trn.v.md
```

### 5. Inspect the BLAKE3 Content-Addressed Graph

```bash
terrane graph examples/snippets/.trn/ring_math.trn
```

### 6. Run, Cross-Compile, & AOT-Compile Plates or `.wasm` Binaries

```bash
# Run an executable Plate natively (interactive TTY prompt when no name is passed)
terrane run examples/greeter
terrane run examples/greeter -- Alice

# Build a standalone native executable (host or cross-target), Wasm module, or Component
terrane build examples/greeter --native -o /tmp/greeter
terrane build examples/greeter --target macos-arm64 -o /tmp/greeter-macos
terrane build examples/greeter --component -o /tmp/greeter.component.wasm

# Run or streaming-AOT-compile any Core Wasm 1.0, WASI Preview 1, or Component .wasm
terrane run /tmp/greeter.component.wasm -- Component
terrane build /tmp/greeter.component.wasm --native -o /tmp/greeter-aot && /tmp/greeter-aot NativeAOT
terrane run app.wasm --aot --fn compute --args 10,20 --fs-root ./sandbox --fs-read-only --json

# Emit individual `.trn` modules directly
terrane emit examples/snippets/.trn/arena_sum.trn -o /tmp/arena_sum.wasm
terrane emit examples/snippets/.trn/arena_sum.trn --component -o /tmp/arena_sum.component.wasm
```

### 7. Verify the 12-Pass Self-Hosted Compiler & Bootstrap Pipeline

```bash
terrane lex plates/compiler/.trn/sexpr_lexer.trn
terrane parse plates/compiler/.trn/sexpr_parser.trn
terrane check plates/compiler/.trn/ir_checker.trn
terrane prove plates/compiler/.trn/smt_vcgen.trn
terrane emit examples/snippets/.trn/hello_world.trn -o /tmp/hello.wasm
terrane bootstrap --check
```

Confirms bit-exact convergence across all 12 compact `.wasm` compiler seeds in `plates/compiler/.trn/bootstrap/` (`475 KB` total) and `plates/cli/.trn/bootstrap/cli.wasm`. To run the full `Stage 0 (vN-1) -> Stage 1 == Stage 2` self-hosting fixed point and CLI/MCP integration test suite:

```bash
./scripts/bootstrap-stage0.sh
python3 scripts/test-native-cli.py --bin-dir .terrane/bootstrap/bin
```
