# Self-Hosting Roadmap

Terrane is designed to replace its Stage-0 Rust compiler **one WebAssembly Component at a time** rather than requiring an all-or-nothing rewrite.

## Stage 0 — Rust Seed & Oracle *(Current)*

- Safe Rust workspace (`unsafe_code = "forbid"`): `terrane-ir`, `terrane-check`, `terrane-smt`, `terrane-wasm`, `terrane-spec`, `terrane-cli`.
- End-to-end pipeline: `.trn` → BLAKE3 graph → checker → Z3 prover → `.wasm` / `.cwasm` AOT → Wasmtime fuel/capability runner → `.trnspec` verifier + `.wit` export + MCP server.

## Stage 1 — Component-by-Component Replacement

Once byte buffers and fixed-layout structs land in the IR, compiler passes are rewritten in Terrane itself behind `.trnspec` / `.wit` boundaries and hot-swapped into the minimal Rust host:

1. `terrane-parse.wasm` — S-expression lexer & canonical AST parser.
2. `terrane-check.wasm` — Type, ownership mode, and capability/effect checker.
3. `terrane-smt.wasm` — SMT-LIB2 verification-condition generator (calling Z3 through an explicit capability import).
4. `terrane-emit.wasm` — Direct WebAssembly binary encoder (LEB128, sections, instruction lowering).

## Stage 2 → Stage 3 — Reproducible Fixed Point

1. Compile the Terrane-written compiler using Stage 0 → **Stage 1 `.wasm`**.
2. Compile the compiler using Stage 1 → **Stage 2 `.wasm`**.
3. Compile the compiler using Stage 2 → **Stage 3 `.wasm`**.
4. Verify **`sha256(stage2.wasm) == sha256(stage3.wasm)`** and AOT-compile Stage 3 into a fast native binary.
