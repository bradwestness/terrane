# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0/).

## [Unreleased]

### Added
- Stage-0 Rust seed workspace (`terrane-ir`, `terrane-check`, `terrane-smt`, `terrane-wasm`, `terrane-cli`).
- Canonical prefix S-expr SSA/ANF IR, parser, canonical printer, and BLAKE3 content-addressed semantic graph store.
- Type, ownership mode (`val`/`mv`/`mut`/`ref`), region, and capability/effect checker with typed holes (`(hole ?name)`) and structured JSON diagnostics.
- SMT-LIB2 verification-condition generator and Z3 solver bridge returning machine-readable JSON counterexamples for `req`, `ens`, `assert`, and loop invariants.
- Direct WebAssembly binary encoder (`wasm-encoder`), `wasmparser` validation, embedded `wasmtime` deterministic runner with instruction fuel profiling, virtualized host capabilities (`io`, `clock`, `rng`), and Cranelift AOT precompilation (`.cwasm`).
- `terrane` CLI (`check`, `prove`, `verify`, `wit`, `graph`, `emit`, `run`, `mcp`) including a JSON-RPC 2.0 stdio MCP compiler oracle server.
- Human-readable `.trnspec` and **Executable Markdown (`.trnspec.md`)** boundary specification crate (`terrane-spec`) with auto-detected dialects, chained comparisons (`0 <= n <= 1024`), Markdown example tables, human byte units (`1 KB`, `8 KB`), capability allow/deny confinement, anti-cheat Z3 contract overlay, Wasm/fuel/arena budget ceilings, deterministic scenario & seeded property execution, `.wit` world export, and `terrane_verify_spec` MCP tool.
- **Project Site & Interactive Browser Wasm Playground (`site/` → `https://terrane.westness.cc`):** Static site + live client-side playground running Terrane's freshly compiled `.wasm` modules (`sexpr_lexer.wasm` 836B, `sexpr_parser.wasm` 1,378B, `ring_math.wasm`, `arena_sum.wasm`, `byte_scan.wasm`, `effect_logger.wasm`) directly in the browser via a bit-for-bit Wasmtime-compatible JS host shim (`site/wasm-host.js`), verified by Deno V8 integration tests (`site/tests/wasm_host.test.js`) and deployed via `.github/workflows/publish-site.yml`.
- **Hierarchical namespaces, monotonic `_policy.trnspec.md` directory ceilings & recursive directory verification:** Added slash-separated namespaces (`a/b/c`) in `.trn` modules, `.trnspec.md` / `.trnspec` specs, qualified callees (`a/b::fn`), and WIT package mapping (`compiler/sexpr_lexer` → `package compiler:sexpr-lexer@0.1.0;`), plus `terrane_spec::policy` monotonic ceiling enforcement, `terrane_spec::workspace::verify_directory`, `terrane verify <specs-dir> <src-dir>`, and `specs/compiler/_policy.trnspec.md` governing `compiler/sexpr_lexer` and `compiler/sexpr_parser`.
- **Stage 1B self-hosting milestone (`compiler/sexpr_parser.trn` → 1,378B `.wasm`):** Iterative, zero-recursion S-expression tree parser written in Terrane itself behind `specs/compiler/sexpr_parser.trnspec.md`, proved 52/52 memory-safe by Z3, exposed via `terrane parse <file>` and `terrane_wasm::parse_sexprs_with_wasm` (plus `run_wasm_with_i64s` host buffer bridge), and verified 100% AST-for-AST & error-for-error identical to Stage-0 Rust across every `.trn` file in the repository (including parsing itself into 698 AST nodes).
- **Stage 1A self-hosting milestone (`compiler/sexpr_lexer.trn` → 836B `.wasm`):** Terrane's S-expression lexer written in Terrane itself behind `specs/compiler/sexpr_lexer.trnspec.md`, proved 24/24 memory-safe by Z3, exposed via `terrane lex <file>` and `terrane_wasm::lex_with_wasm`, and verified 100% token-for-token identical to the Stage-0 Rust lexer on every `.trn` file in the repository (including lexing itself).
- Compiler primitives for self-hosting: `bytes` linear-memory byte buffers (`alloc_bytes`, `load_u8`, `store_u8`, `len`), bitwise/shift operators (`band`, `bor`, `bxor`, `shl`, `shr`, `shr_u`) with 64-bit Z3 bit-vector SMT verification, structured loop `(break)`/`(continue)` with loop-invariant verification, safe Rust ↔ Wasm linear-memory byte/`i64` host bridge (`run_wasm_with_bytes`), and `examples/byte_scan.trn` + `specs/byte_scan.trnspec.md`.
- GitHub Wiki documentation under `docs/` and automated `.github/workflows/publish-wiki.yml` sync workflow.
