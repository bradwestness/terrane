# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**. Humans author VerifiedMark specs (`.trn.v.md`), AI agents write canonical `.trn` implementations inside each Plate's hidden `.trn/` folder, and Z3 formal proofs + runtime export guards + deterministic WebAssembly execution verify every boundary mechanically.

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined WebAssembly modules docking into a minimal host kernel.

## Architecture Overview

```text
  [ Human ]  ──►  .trn.v.md Boundary (capabilities + contracts + budgets + scenarios)
                       │
                       ▼
  [ Agent ]  ◄──►  BLAKE3 Semantic Graph + MCP Compiler Oracle (JSON + Typed Holes)
                       │  (Canonical SSA/ANF + Ownership Modes + Effects + Z3 SMT)
                       ▼
              Validated WebAssembly (.wasm) ──► Wasmtime Deterministic Sandbox & AOT (.cwasm)
```

## Core Principles

1. **Human Specs, Agent Implementations:** Humans write and review [[`.trn.v.md` boundary specs|Spec-Format]]—capabilities, contracts, resource budgets, examples, fuzz properties, and executable Mermaid diagrams—never `.trn` bodies.
2. **Hyper-Local Explicitness:** Zero implicit coercions, zero ambient authority, zero hidden allocations. Every function declares parameter ownership (`val`/`mv`/`mut`/`ref`) and capability effects (`alloc`, `io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`).
3. **Proof-Carrying Code:** Preconditions, postconditions, loop invariants, termination measures, quantified slice invariants, division safety, and buffer bounds are proved in **Z3** with structured JSON counterexamples.
4. **Self-Hosted Mechanical Confidence:** All **12 / 12** compiler, optimizer, spec, linking, verification, value/oracle, and docgen passes run from bit-exact `Stage 2 == Stage 3` fixed-point `.wasm` seeds (`415 KB`), backed by the [[Five Pillars of Agentic Coding Confidence|Agentic-Confidence]].

## Reference Index

- [[Getting Started|Getting-Started]] — Install prerequisites (or download pre-built binaries from [GitHub Releases](https://github.com/bradwestness/terrane/releases)) and run your first verified workflow.
- [[Human Spec Format (.trn.v.md)|Spec-Format]] — Authoring `.trn.v.md` boundaries, `_plate.trn.v.md` ceilings, executable Mermaid diagrams, and `.wit` export.
- [[Terrane VerifiedMark Conformance|Spec-Format-Specification]] — How Terrane implements [VerifiedMark Core `v0.2`](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md) + the canonical [WebAssembly Profile (`verifiedmark-wasm/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md).
- [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] — Mechanical verification guarantees replacing code-review loops & the 12-pass self-hosted fixed point.
- [[Terranes & Plates|Modules-and-Packages]] — Standalone Plate layout (`plates/<name>/` + `.trn/`), BLAKE3 Merkle pinning, capability attenuation, and tree-shaking.
- [[Standard Library & Async|Standard-Library-and-Async]] — Capability-stratified `std` meta-plate (40 terranes), structured `scope`/`join`/`race`/`SimChan`, and DST.
- [[Verification & Wasm AOT|Verification-and-Wasm]] — Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), runtime export guards, Wasm linear arenas, and Cranelift AOT.
- [[Language IR & Graph|Language-IR]] — Canonical prefix SSA/ANF syntax, ownership modes, effects, and BLAKE3 content addressing (for agents and compiler contributors).
- [[MCP Compiler Oracle|MCP-Oracle]] — Connecting AI coding agents to `terrane mcp`.
- [GitHub Releases](https://github.com/bradwestness/terrane/releases) — Pre-built Linux, macOS, and Windows binaries, SHA-256 checksums, and `terrane-verifiedmark-linter-*.wasm`.

## VerifiedMark Ecosystem

Terrane implements the canonical [VerifiedMark](https://verifiedmark.westness.cc/) WebAssembly profile alongside five sibling ecosystem verifiers sharing the same core specification and conformance corpus:

| Verifier | Ecosystem Profile | Spec Suffix |
| :--- | :--- | :--- |
| **[Terrane](https://github.com/bradwestness/terrane)** | [WebAssembly (`verifiedmark-wasm/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) | `*.wasm.v.md` / `*.trn.v.md` |
| **[Floorplan](https://github.com/bradwestness/Floorplan)** | [.NET / C# (`verifiedmark-dotnet/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/dotnet.md) | `*.cs.v.md` |
| **[Plimsoll](https://github.com/bradwestness/plimsoll)** | [Rust (`verifiedmark-rust/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/rust.md) | `*.rs.v.md` |
| **[Antivenin](https://github.com/bradwestness/antivenin)** | [Python (`verifiedmark-python/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/python.md) | `*.py.v.md` |
| **[Storeypole](https://github.com/bradwestness/storeypole)** | [Go (`verifiedmark-go/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/go.md) | `*.go.v.md` |
| **[Portafilter](https://github.com/bradwestness/portafilter)** | [TypeScript (`verifiedmark-ts/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/typescript.md) | `*.ts.v.md` / `*.js.v.md` |
