# Terrane

**Terrane** is a 100% self-hosted, agent-first systems programming language built for **agentic coding confidence**. Humans author VerifiedMark specs (`.trn.v.md`), AI agents write canonical `.trn` implementations inside each Plate's hidden `.trn/` folder, and Z3 formal proofs + runtime export guards + native bare-metal / WebAssembly execution verify every boundary mechanically.

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like capability-confined modules docking into a verified Plate.

## Architecture Overview

```text
  [ Human ]  ──►  .trn.v.md Boundary (capabilities + contracts + budgets + scenarios)
                       │
                       ▼
  [ Agent ]  ◄──►  BLAKE3 Semantic Graph + MCP Compiler Oracle (JSON + Typed Holes)
                       │  (Canonical SSA/ANF + Ownership Modes + Effects + Z3 SMT)
                       ▼
          Validated WebAssembly (.wasm / Component)  ──►  Direct Native AOT
          (Linux x86-64/ARM64 ELF64 · macOS ARM64 Mach-O · Windows x86-64 PE64)
```

## Core Principles

1. **Human Specs, Agent Implementations:** Humans write and review [[`.trn.v.md` boundary specs|Spec-Format]]—capabilities, contracts, resource budgets, examples, fuzz properties, and executable Mermaid diagrams—never `.trn` bodies.
2. **Hyper-Local Explicitness:** Zero implicit coercions, zero ambient authority, zero hidden allocations. Every function declares parameter ownership (`val`/`mv`/`mut`/`ref`) and capability effects (`alloc`, `io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`, `smt`).
3. **Proof-Carrying Code:** Preconditions, postconditions, loop invariants, termination measures, quantified slice invariants, division safety, and buffer bounds are proved in **Z3** with structured JSON counterexamples.
4. **100% Self-Hosted Mechanical Confidence:** All five capability-scoped native toolchain binaries (`terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`) bootstrap directly from the pinned previous GitHub Release (`Stage 0 -> Stage 1 == Stage 2` bit-exact across Linux, macOS, and Windows), while the **12 / 12** compact `.wasm` compiler seeds (`475 KB`) remain verified bit-exact as the architecture-neutral new-target fallback. Backed by the [[Five Pillars of Agentic Coding Confidence|Agentic-Confidence]].

## Reference Index

- [[Getting Started|Getting-Started]] — Install the pre-built toolchain (or bootstrap from source with zero external compilers) and run your first verified workflow.
- [[Terrane Language Reference|Language-Reference]] — Complete `.trn` language reference: syntax, types, ownership modes, expressions, control flow, `arena_scope`, host operations, native targets, and diagnostic codes.
- [[Human Spec Format (.trn.v.md)|Spec-Format]] — Authoring `.trn.v.md` boundaries, `_plate.trn.v.md` ceilings, executable Mermaid diagrams, and `.wit` export.
- [[Terrane VerifiedMark Conformance|Spec-Format-Specification]] — How Terrane implements [VerifiedMark Core (`verifiedmark-core/0.4`)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md) + the canonical [WebAssembly Profile (`verifiedmark-wasm/0.4`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md).
- [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] — Mechanical verification guarantees replacing code-review loops & the 12-pass self-hosted fixed point.
- [[Terranes & Plates|Modules-and-Packages]] — Standalone Plate layout (`plates/<name>/` + `.trn/`), BLAKE3 Merkle pinning, capability attenuation, and tree-shaking.
- [[Standard Library & Async|Standard-Library-and-Async]] — Capability-stratified `std` meta-plate, structured `scope`/`join`/`race`/`SimChan`, and DST.
- [[Pave Web Framework|Pave-Web-Framework]] — The paved path for compile-time verified Terrane web apps (`plates/ext/pave/`, `views/*.{html,xml,svg}`, `## Assets`, HTMX progressive enhancement, and `terrane dev` live reload).
- [[Verification, Wasm & Native AOT|Verification-and-Wasm]] — Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), pure-Terrane Wasm/WASI/Component runtime, Streaming Near-Native Wasm AOT (hardware SSE2/ARM64 FP), and 4-platform native cross-compilation.
- [[MCP Compiler Oracle|MCP-Oracle]] — Connecting AI coding agents to `terrane mcp`.
- [GitHub Releases](https://github.com/bradwestness/terrane/releases) — Pre-built Linux, macOS, and Windows binaries, SHA-256 checksums, and `terrane-verifiedmark-linter-*.wasm`.
- [VerifiedMark](https://verifiedmark.westness.cc/) & [WebAssembly Profile (`verifiedmark-wasm/0.4`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) — Open core specification and canonical profile implemented by Terrane.
