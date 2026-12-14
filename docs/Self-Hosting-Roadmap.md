# Self-Hosting Roadmap

Terrane is designed to replace its Stage-0 Rust compiler **one WebAssembly Component at a time** rather than requiring an all-or-nothing rewrite.

## Stage 0 — Rust Seed, Compiler Primitives & Oracle *(Current)*

- Safe Rust workspace (`unsafe_code = "forbid"`): `terrane-ir`, `terrane-check`, `terrane-smt`, `terrane-wasm`, `terrane-spec`, `terrane-cli`.
- End-to-end pipeline: `.trn` → BLAKE3 graph → checker → Z3 prover → `.wasm` / `.cwasm` AOT → Wasmtime fuel/capability runner → `.trnspec.md` / `.trnspec` verifier + `.wit` export + MCP server.
- Compiler primitives ready: `bytes` linear-memory buffers (`alloc_bytes`, `load_u8`, `store_u8`, `len`), bitwise/shift ops (`band`/`bor`/`bxor`/`shl`/`shr`/`shr_u`), structured `(break)`/`(continue)`, and the safe Rust ↔ Wasm linear-memory byte/`i64` bridge (`run_wasm_with_bytes`).

## Stage 1 — Component-by-Component Replacement *(In Progress)*

Compiler passes are rewritten in Terrane itself behind `.trnspec.md` / `.wit` boundaries and hot-swapped into the minimal Rust host:

1. **`compiler/sexpr_lexer.trn` (`terrane-lex.wasm`)** *(Shipped!)* — S-expression & UTF-8 string literal lexer emitting a packed linear-memory token buffer (`1.1 KB` `.wasm`, `32/32` Z3 proofs, verified 100% token-for-token identical to Stage-0 Rust via `terrane lex`).
2. **`compiler/sexpr_parser.trn` (`terrane-parse.wasm`)** *(Shipped!)* — Iterative, zero-recursion S-expression tree parser emitting a flat 4-word node arena (`1.6 KB` `.wasm`, `52/52` Z3 proofs, verified 100% AST-for-AST & error-for-error identical to Stage-0 Rust via `terrane parse`).
3. **`compiler/ir_checker.trn` (`terrane-check.wasm`)** *(Shipped!)* — Iterative, zero-recursion structural IR, capability/effect (including payload-enum `alloc`), structured-loop, and typed-hole checker (`7.7 KB` `.wasm`, `201/201` Z3 proofs, via `terrane check --self-hosted`).
4. **`compiler/wasm_emit.trn` (`terrane-emit.wasm`)** *(Shipped!)* — Direct WebAssembly 1.0/2.0 binary encoder (LEB128, all Wasm sections including Section 11 Data strings, structs, bulk `memory.copy`, dynamic `memory.grow`, unit & payload `enum`s, nested exhaustive `match`, control flow, arenas, host imports; `29.6 KB` `.wasm`, `1,147/1,147` Z3 proofs) via `terrane emit --self-hosted`.
5. **`compiler/smt_vcgen.trn` (`terrane-smt.wasm`)** *(Shipped!)* — Path-sensitive, interprocedural SMT-LIB2 verification-condition generator with full `struct`, `enum`, `make`, `is`, `tag`, and `match` reasoning (`33.1 KB` `.wasm`, `1,060/1,060` Z3 proofs, running via `terrane prove --self-hosted` and live with official `z3.wasm` in the browser at `terrane.westness.cc`!).
6. **`compiler/spec_parser.trn` (`spec_parser.wasm`)** *(Shipped!)* — Stage 3A self-hosted Executable Markdown (`.trnspec.md`, `_policy.trnspec.md`, `_plate.trnspec.md`) parser (`11.5 KB` `.wasm`, `532/532` Z3 proofs), verified 100% parity with Stage-0 Rust across all 47 `.trnspec.md` files in the repository.
7. **`compiler/plate_linker.trn` (`plate_linker.wasm`)** *(Shipped!)* — Stage 3B self-hosted monotonic `_policy.trnspec.md` ceiling composer, module capability-boundary checker, Kahn's Plate cycle detector, and monotone-fixpoint capability-attenuated call-graph tree-shaker (`2.8 KB` `.wasm`, `89/89` Z3 proofs — **3,173/3,173 combined Z3 proofs across all 7 compiler passes**). All **7** self-hosted compiler passes reach a **bit-for-bit Stage 2 == Stage 3 fixed point (`stage2 == stage3`)**!

Because every Stage-1 component compiles to standard, zero-dependency core WebAssembly, these same `.wasm` binaries run directly in the live browser playground at [terrane.westness.cc](https://terrane.westness.cc).

## Stage 2 → Stage 3 — Reproducible Fixed Point (Path A & Path B)

1. Compile the Terrane-written compiler using Stage 0 → **Stage 1 `.wasm`**.
2. Compile the compiler using Stage 1 → **Stage 2 `.wasm`**.
3. Compile the compiler using Stage 2 → **Stage 3 `.wasm`**.
4. Verify **`sha256(stage2.wasm) == sha256(stage3.wasm)`** — **Path A milestone**: all 6 Rust compiler crates are fully replaced by a self-compiling `terrane.wasm` binary runnable on any WASI runtime or browser (with Cranelift AOT for bare-metal speed).
5. **Path B (Optional Bare-Metal Native Self-Hosting):** Add a direct x86-64/ARM64 ELF/Mach-O backend (`compiler/native_emit.trn`) alongside `compiler/wasm_emit.trn` so Terrane compiles itself directly to standalone native machine-code binaries with zero Rust and zero external runtime.
