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
- Compiler primitives for self-hosting: `bytes` linear-memory byte buffers (`alloc_bytes`, `load_u8`, `store_u8`, `len`), bitwise/shift operators (`band`, `bor`, `bxor`, `shl`, `shr`, `shr_u`) with 64-bit Z3 bit-vector SMT verification, structured loop `(break)`/`(continue)` with loop-invariant verification, safe Rust ↔ Wasm linear-memory byte/`i64` host bridge (`run_wasm_with_bytes`), and `examples/byte_scan.trn` + `specs/byte_scan.trnspec.md`.
- GitHub Wiki documentation under `docs/` and automated `.github/workflows/publish-wiki.yml` sync workflow.
