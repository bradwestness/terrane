# Terrane Documentation

**Terrane** is a 100% self-hosted, agent-first systems programming language built for **agentic coding confidence**. Humans author concise VerifiedMark specifications (`.trn.v.md`), AI agents synthesize the hidden `.trn` implementations, and Z3 formal proofs + capability confinement + deterministic WebAssembly & native AOT verification check every boundary mechanically.

> **Terminology:** A **terrane** is a single verified module (`.trn.v.md` + `.trn`). A **Plate** is Terrane's self-contained package/project directory anchored by `_plate.trn.v.md`, enforcing one capability sandbox and resource ceiling over its modules. See [[Terranes & Plates|Modules-and-Packages]].

---

## Choose Your Path

| Goal | Start With | Next Steps |
| :--- | :--- | :--- |
| **Try Terrane in 5 minutes** | [[Getting Started\|Getting-Started]] | [[Editor, Tree-sitter & LSP Setup\|Editor-Setup]] · [[MCP Compiler Oracle\|MCP-Oracle]] |
| **Build a CLI, API, or Container Service** | [[Building Apps & Architecture\|Building-Apps]] | [[Extensions Directory\|Extensions]] · [[GraphQL, OData v4 & QueryPlan\|Ext-GraphQL-OData-and-API-Query]] · [[Docker & OCI Images\|Docker-and-Containers]] |
| **Build a Web, Desktop, Mobile, or Static Site** | [[Pave Framework\|Pave-Web-Framework]] ([Overview](https://terrane.westness.cc/pave.html)) | [[Tarmac Views\|Pave-Views-and-Templates]] · [[Slipform SSG\|Slipform]] · [[Auth & Policies\|Pave-Auth-Security-and-Policies]] · [[Desktop & Mobile\|Pave-Desktop]] |
| **Build an Event-Driven or Rules Service** | [[Weir Framework\|Weir]] ([Overview](https://terrane.westness.cc/weir.html)) | [[Sources & Fault Isolation\|Weir-Sources-Sinks-and-Fault-Isolation]] · [[Valves & Decisions\|Weir-Valves-Rules-Decisions-and-Caching]] · [[Simulation & Ops\|Weir-Topologies-Simulation-and-Ops]] |
| **Learn the Spec, Language & Standard Library** | [[Human Spec Format (.trn.v.md)\|Spec-Format]] | [[CLI Reference\|CLI-Reference]] · [[Language Reference (.trn)\|Language-Reference]] · [[Standard Library & Async\|Standard-Library-and-Async]] |

---

## Core Architecture & Governance

- **[[Agentic Confidence (5 Pillars)|Agentic-Confidence]]** · **[[Verification, Wasm & Native AOT|Verification-and-Wasm]]** · **[[Terrane VerifiedMark Profile (0.5)|Spec-Format-Specification]]**
- **[[Compatibility & 1.0 Stability Policy|Compatibility-Policy]]** · **[[Security & 1.0 TCB Threat Model|Security-and-Threat-Model]]** · **[[Contributing & Self-Hosting|Contributing-and-Self-Hosting]]**

## Interactive Tools & Community

- **[Live Browser Workbench](https://terrane.westness.cc/#playground)** — Compile `.trn.v.md` specs and run `z3.wasm` counterexamples directly in your browser.
- **[Generated API Reference](https://terrane.westness.cc/api/)** — Searchable API docs across all `std/`, `ext/`, and `ffi/` Plates.
- **[Flagship Examples](https://github.com/bradwestness/terrane/tree/main/examples)** — Runnable apps (`greeter`, `notes`, `orderhub`, `weather`, `ruleflow`, `host_telemetry`, `mobile_notes`, `polyglot`, `skypulse`, `peercall`).
- **[GitHub Discussions](https://github.com/bradwestness/terrane/discussions)** — Q&A, Show & Tell, and Design RFCs.
