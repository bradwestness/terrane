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
cargo run -- check .trn/examples/ring_math.trn
cargo run -- check .trn/examples/ring_math.trn --json
```

### 2. Formal SMT Verification with Z3

```bash
cargo run -- prove .trn/examples/arena_sum.trn
```

Proves `alloc >= 0`, loop invariant entry & preservation, static `load`/`store` buffer bounds (`0 <= idx < len`), and function postconditions.

### 3. Verify Against a Human `.trn.md` Boundary

Terrane uses a **convention-over-configuration `plates/` + `.trn/`** layout: human specs live in `plates/<path>.trn.md`, and checked-in agent implementations mirror them in `.trn/<path>.trn`. You can pass just the spec file, a directory, or no arguments at all:

```bash
cargo run -- verify plates/examples/ring_math.trn.md
cargo run -- verify plates/examples/arena_sum.trn.md
cargo run -- verify plates/compiler
cargo run -- verify
```

Runs the full 6-gate pipeline: static check → capability confinement → export signatures → anti-cheat Z3 contract proofs → `.wasm` size budget → deterministic scenarios, seeded properties, and fuel/arena budgets.

### 4. Export a WebAssembly Component `.wit` World

```bash
cargo run -- wit plates/examples/arena_sum.trn.md
```

### 5. Inspect the BLAKE3 Content-Addressed Graph

```bash
cargo run -- graph .trn/examples/ring_math.trn
```

### 6. Emit `.wasm` or Cranelift AOT (`.cwasm`) & Run Deterministically

```bash
cargo run -- emit .trn/examples/arena_sum.trn -o /tmp/arena_sum.wasm
cargo run -- emit .trn/examples/arena_sum.trn -o /tmp/arena_sum.cwasm --aot
cargo run -- run .trn/examples/hello_world.trn --fn greet --args 3
cargo run -- run .trn/examples/arena_sum.trn --fn fill_and_sum --args 10
cargo run -- run .trn/examples/effect_logger.trn --fn emit_sample --args 3 --seed 42
```

### 7. Run the 11-Pass Self-Hosted WebAssembly Compiler & Bootstrap Pipeline

```bash
cargo run -- lex .trn/compiler/sexpr_lexer.trn
cargo run -- parse .trn/compiler/sexpr_parser.trn
cargo run -- check .trn/compiler/ir_checker.trn
cargo run -- prove .trn/compiler/smt_vcgen.trn
cargo run -- emit .trn/examples/hello_world.trn -o /tmp/hello.wasm
cargo run -- verify plates/compiler
cargo run --release -- bootstrap --check
```

Verifies all 11 self-hosted compiler passes under `plates/compiler/_policy.trn.md` and confirms bit-exact `Stage 2 == Stage 3` self-compilation fixed-point convergence across every embedded seed in `.trn/compiler/bootstrap/`.
