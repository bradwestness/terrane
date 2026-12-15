# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**: humans author concise `.trn.md` boundary specs, AI agents write canonical `.trn` implementations, and Z3 formal proofs + runtime export guards + deterministic WebAssembly execution verify every boundary mechanically.

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like self-hosting WebAssembly components docking into a minimal capability host.

## Architecture Overview

```text
  [ Human ]  ──►  .trn.md Boundary (capabilities + contracts + budgets + scenarios)
                       │
                       ▼
  [ Agent ]  ◄──►  BLAKE3 Semantic Graph + MCP Compiler Oracle (JSON + Typed Holes)
                       │  (Canonical SSA/ANF + Ownership Modes + Effects + Z3 SMT)
                       ▼
              Validated WebAssembly (.wasm) ──► Wasmtime Deterministic Sandbox & AOT (.cwasm)
```

## Core Principles

1. **Human Specs, Agent Implementations:** Humans write and review Executable Markdown [`.trn.md` boundary files](Spec-Format) declaring capabilities, contracts, resource budgets, scenarios, and executable Mermaid diagrams—never implementation bodies.
2. **Hyper-Local Explicitness:** Zero implicit coercions, zero ambient authority, zero hidden allocations. Every function signature declares its parameter modes (`val`/`mv`/`mut`/`ref`) and capability effects (`io`/`clock`/`rng`/`alloc`).
3. **Proof-Carrying Code:** Preconditions (`req`), postconditions (`ens`), loop invariants (`inv`), inline assertions (`assert`), division-by-zero safety, and buffer bounds are verified by **Z3**, returning concrete JSON counterexamples on failure.
4. **Bare-Metal Wasm & AOT:** Compiles directly to validated zero-GC WebAssembly binaries with bump-allocated linear memory arenas, deterministic Wasmtime fuel profiling, and Cranelift AOT precompilation (`.cwasm`).
5. **Self-Hosted & Mechanical Confidence:** All 10 compiler, spec, docgen, and oracle passes run from bit-exact `Stage 2 == Stage 3` fixed-point `.wasm` seeds, backed by the [[Five Pillars of Agentic Coding Confidence|Agentic-Confidence]] so shipping agent-written code never depends on LLM code-review loops.

## Documentation

- [[Getting Started|Getting-Started]] — Install prerequisites and run your first verified `.trn` + `.trn.md` workflow.
- [[Language IR & Graph|Language-IR]] — Canonical prefix SSA/ANF syntax, types, ownership modes, effects, and BLAKE3 content addressing.
- [[Human Spec Format (.trn.md)|Spec-Format]] — Writing `.trn.md` boundaries, anti-cheat contract verification, budgets, executable Mermaid diagrams, and `.wit` export.
- [[Modules & Plates|Modules-and-Packages]] — Terranes (modules), Plates & meta-plates, capability-attenuated `## Dependencies`, BLAKE3 Merkle pins, and OCI distribution.
- [[Standard Library & Async|Standard-Library-and-Async]] — Tiered `std` meta-plate (`std/core`, `std/alloc`, `std/io`, `std/time`, `std/rand`), structured concurrency, and three-layer DST specs.
- [[Verification & Wasm AOT|Verification-and-Wasm]] — Z3 SMT encoding, counterexamples, Wasm linear memory arenas, fuel profiling, and AOT compilation.
- [[MCP Compiler Oracle|MCP-Oracle]] — Connecting AI coding agents to `terrane mcp`.
- [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] — How Terrane's five mechanical verification pillars replace code-review loops, plus the 10-pass self-hosted fixed-point architecture.
