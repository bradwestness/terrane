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
- `terrane` CLI (`check`, `prove`, `graph`, `emit`, `run`, `mcp`) including a JSON-RPC 2.0 stdio MCP compiler oracle server.
