# Getting Started

## Prerequisites

- **Rust** 1.97+ (Edition 2024)
- **[Z3](https://github.com/Z3Prover/z3)** on `PATH` (for `terrane prove` and `terrane verify`)

## Clone & Build

```bash
git clone https://github.com/bradwestness/terrane.git
cd terrane
cargo test --workspace
```

## CLI Walkthrough

### 1. Static Type, Ownership & Capability Check

```bash
cargo run -- check plates/examples/.trn/ring_math.trn
cargo run -- check plates/examples/.trn/ring_math.trn --json
```

### 2. Formal SMT Verification with Z3

```bash
cargo run -- prove plates/examples/.trn/arena_sum.trn
```

Proves `alloc >= 0`, loop invariant entry & preservation, static `load`/`store` buffer bounds (`0 <= idx < len`), and function postconditions.

### 3. Verify Against a Human `.trn.v.md` Boundary

Terrane uses **standalone Plates with local `.trn/` folders**: each Plate holds its human `.trn.v.md` specs and `_plate.trn.v.md` manifest at the top level, with checked-in verified agent implementations hidden in `<plate>/.trn/<name>.trn`. You can pass just the spec file, a Plate directory, or no arguments at all:

```bash
cargo run -- verify plates/examples/ring_math.trn.v.md
cargo run -- verify plates/examples/arena_sum.trn.v.md
cargo run -- verify plates/compiler
cargo run -- verify
```

Runs the full 6-gate pipeline: static check → capability confinement → export signatures → anti-cheat Z3 contract proofs → `.wasm` size budget → deterministic scenarios, seeded properties, and fuel/arena budgets.

### 4. Export a WebAssembly Component `.wit` World

```bash
cargo run -- wit plates/examples/arena_sum.trn.v.md
```

### 5. Inspect the BLAKE3 Content-Addressed Graph

```bash
cargo run -- graph plates/examples/.trn/ring_math.trn
```

### 6. Run & Build Executable Plates (or Emit Individual Terranes)

```bash
# Zero-flag executable Plate execution (convention `main.trn.v.md` or `_plate.trn.v.md` `## Entrypoint`)
cargo run -- run
cargo run -- run -- Alice
cargo run -- build greeter --verify
cargo run -- build greeter --aot

# Or emit/run individual `.trn` files directly
cargo run -- emit plates/examples/.trn/arena_sum.trn -o /tmp/arena_sum.wasm
cargo run -- emit plates/examples/.trn/arena_sum.trn -o /tmp/arena_sum.cwasm --aot
cargo run -- run plates/examples/.trn/hello_world.trn --fn greet --args 3
cargo run -- run plates/examples/.trn/arena_sum.trn --fn fill_and_sum --args 10
cargo run -- run plates/examples/.trn/effect_logger.trn --fn emit_sample --args 3 --seed 42
```

### 7. Run the 11-Pass Self-Hosted WebAssembly Compiler & Bootstrap Pipeline

```bash
cargo run -- lex plates/compiler/.trn/sexpr_lexer.trn
cargo run -- parse plates/compiler/.trn/sexpr_parser.trn
cargo run -- check plates/compiler/.trn/ir_checker.trn
cargo run -- prove plates/compiler/.trn/smt_vcgen.trn
cargo run -- emit plates/examples/.trn/hello_world.trn -o /tmp/hello.wasm
cargo run -- verify plates/compiler
cargo run --release -- bootstrap --check
```

Verifies all 12 self-hosted compiler and optimizer passes under `plates/compiler/_plate.trn.v.md` and confirms bit-exact `Stage 2 == Stage 3` self-compilation fixed-point convergence across every embedded seed in `plates/compiler/.trn/bootstrap/`.
