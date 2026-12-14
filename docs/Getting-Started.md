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
cargo run -- run examples/arena_sum.trn --fn fill_and_sum --args 10
cargo run -- run examples/effect_logger.trn --fn emit_sample --args 3 --seed 42
```

### 7. Run the 3-Stage Self-Hosted WebAssembly Compiler Pipeline

```bash
cargo run -- lex compiler/sexpr_lexer.trn
cargo run -- parse compiler/sexpr_parser.trn
cargo run -- check --self-hosted compiler/ir_checker.trn
cargo run -- verify specs/compiler compiler
```

Compiles `compiler/sexpr_lexer.trn` (836 B `.wasm`, 24/24 Z3 proofs), `compiler/sexpr_parser.trn` (1,378 B `.wasm`, 52/52 Z3 proofs), and `compiler/ir_checker.trn` (5,709 B `.wasm`, 159/159 Z3 proofs), verifies all three recursively under `specs/compiler/_policy.trnspec.md` (235/235 combined proofs), and chains them inside Wasmtime to lex, parse, and check their own source code!
