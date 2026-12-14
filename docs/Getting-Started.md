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
cargo run -- check examples/ring_math.trn
cargo run -- check examples/ring_math.trn --json
```

### 2. Formal SMT Verification with Z3

```bash
cargo run -- prove examples/arena_sum.trn
```

Proves `alloc >= 0`, loop invariant entry & preservation, static `load`/`store` buffer bounds (`0 <= idx < len`), and function postconditions.

### 3. Verify Against a Human `.trnspec.md` (or `.trnspec`) Boundary

```bash
cargo run -- verify specs/ring_math.trnspec.md examples/ring_math.trn
cargo run -- verify specs/arena_sum.trnspec.md examples/arena_sum.trn
```

Runs the full 6-gate pipeline: static check → capability confinement → export signatures → anti-cheat Z3 contract proofs → `.wasm` size budget → deterministic scenarios, seeded properties, and fuel/arena budgets.

### 4. Export a WebAssembly Component `.wit` World

```bash
cargo run -- wit specs/arena_sum.trnspec.md
```

### 5. Inspect the BLAKE3 Content-Addressed Graph

```bash
cargo run -- graph examples/ring_math.trn
```

### 6. Emit `.wasm` or Cranelift AOT (`.cwasm`) & Run Deterministically

```bash
cargo run -- emit examples/arena_sum.trn -o /tmp/arena_sum.wasm
cargo run -- emit examples/arena_sum.trn -o /tmp/arena_sum.cwasm --aot
cargo run -- run examples/hello_world.trn --fn greet --args 3
cargo run -- run examples/arena_sum.trn --fn fill_and_sum --args 10
cargo run -- run examples/effect_logger.trn --fn emit_sample --args 3 --seed 42
```

### 7. Run the 5-Stage Self-Hosted WebAssembly Compiler & Prover Pipeline

```bash
cargo run -- lex compiler/sexpr_lexer.trn
cargo run -- parse compiler/sexpr_parser.trn
cargo run -- check --self-hosted compiler/ir_checker.trn
cargo run -- prove --self-hosted compiler/smt_vcgen.trn
cargo run -- emit --self-hosted examples/hello_world.trn -o /tmp/hello.wasm
cargo run -- verify specs/compiler compiler
```

Compiles `sexpr_lexer.trn` (1.1 KB, 32/32 Z3 proofs), `sexpr_parser.trn` (1.4 KB, 52/52 Z3 proofs), `ir_checker.trn` (5.8 KB, 162/162 Z3 proofs), `smt_vcgen.trn` (21.6 KB, 716/716 Z3 proofs — and self-proves all 740/740 of its own obligations!), and `wasm_emit.trn` (17.8 KB, 716/716 Z3 proofs), verifies all five recursively under `specs/compiler/_policy.trnspec.md` (**1,678/1,678** combined Z3 proofs), and reaches a bit-exact Stage 2 == Stage 3 self-compilation fixed point across all 5 passes!
