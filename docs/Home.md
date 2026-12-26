# Terrane Documentation

**Terrane** is an experimental (`0.x`), 100% self-hosted, agent-first systems programming language built for **agentic coding confidence**. Humans author concise VerifiedMark specifications (`.trn.v.md`), AI agents synthesize the hidden canonical `.trn` implementations, and Z3 formal proofs + capability confinement + bare-metal / WebAssembly verification mechanically check implementations against those boundaries. See [[Compatibility & Support Policy|Compatibility-Policy]] for pre-1.0 maturity and supported platforms.

> **What is a Plate?** In geology, a *terrane* is a distinct crustal fragment that accretes onto a tectonic *plate* along an explicit fault boundary. In Terrane, a **terrane** is a single verified module (`.trn.v.md` + `.trn`), and a **Plate** is Terrane's self-contained package/project unit (like a Rust crate or Go module)—a directory anchored by `_plate.trn.v.md` that groups terranes (and optional views, assets, tests, or sub-plates) under a shared capability sandbox and resource ceiling. See [[Terranes & Plates|Modules-and-Packages]].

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

---

## Start Here

- **[[Getting Started|Getting-Started]]** — Install Terrane, scaffold your first Plate with `terrane init`, watch Z3 catch a bug, compile a standalone native binary, and connect your AI agent.
- **[Flagship Examples](https://github.com/bradwestness/terrane/tree/main/examples)** — Runnable apps from a 730-byte CLI (`greeter`) to an SQLite + Google OAuth/OIDC + Pave Wasm HATEOAS app (`notes`), zero-Electron Pave Native desktop hardware monitor (`host_telemetry`), Weir + Kafka Z3-verified rules engine (`ruleflow`), live weather dashboard (`weather`), Rust FST + BM25 polyglot search (`polyglot`), and live Bluesky Jetstream radar + Three.js 3D word cloud (`skypulse`).
- **[Live Browser Playground](https://terrane.westness.cc)** — Try the WebAssembly compiler + `z3.wasm` verifier in your browser with zero install.

## Guides

- **[[Building Apps & Extensions|Building-Apps]]** — Architecture overview for `plates/ext/`, declarative `## Config`/`## Services`/`## Routes`/`## Grpc`, Polyglot `.wasm` imports, and cross-compilation.
- **[[Extensions (`plates/ext/` & `ffi/`)|Extensions]]** — Consumer usage guides covering all **36** first-party extension plates & **14** FFI bindings: [[HTTP, TLS 1.3 & gRPC|Ext-HTTP-TLS-and-gRPC]], [[Auth, Identity & CEL|Ext-Auth-and-CEL]], [[SQL Databases & Storage|Ext-Relational-Databases-and-Storage]], [[NoSQL, Analytics, Search & S3|Ext-NoSQL-Analytics-Search-and-S3]], [[Messaging & Streaming|Ext-Messaging-and-Streaming]], [[Browser Wasm & Web APIs|Ext-Browser-Wasm]], [[Host, Config, CLI & OTel|Ext-Host-Config-CLI-and-Observability]], and [[XML, Testcontainers, Bench & FFI|Ext-XML-Testcontainers-Bench-and-FFI]].
- **[[Pave Framework Family|Pave-Web-Framework]]** — Three paved paths over one Z3-verified `Only: alloc` core ([Pave Family Monograph](https://terrane.westness.cc/pave.html)): **Pave (Web)** (`terrane init --pave`/`--api` + `pave-architect` skill, [[Routing & Controllers|Pave-Routing-and-Requests]], [[Views & Layouts|Pave-Views-and-Templates]], [[Static Assets|Pave-Assets-and-Static-Files]], [[HATEOAS & Browser Wasm|Pave-HATEOAS-and-Browser-Wasm]], [[Forms & Flash|Pave-Forms-Data-Binding-and-Flash]], [[Auth, CSRF & Policies|Pave-Auth-Security-and-Policies]], [[Real-Time SSE/WS & PubSub|Pave-Realtime-SSE-and-WebSockets]], [[Persistence, Ops & Testing|Pave-Data-Persistence-Observability-and-Testing]]), **[[Pave Native (Desktop) & Mobile|Pave-Native]]** (zero-Electron Linux/macOS/Windows WebViews + D-Bus SNI tray + live OS theme sync), and Pave Mobile (roadmap).
- **[[Weir Stocks & Flows Framework|Weir]]** — Z3-verified stocks, damping valves, `terrane init --weir` + `weir-architect` skill, Mermaid-to-Terrane codegen (`terrane gen weir`), live `terrane dev` hot-reload, interactive `/simulate` What-If UI, and OTel-instrumented control-plane dashboard (`ext/weir`).
- **[[MCP Compiler Oracle|MCP-Oracle]]** — Wire Claude Code, Cursor, VS Code, or custom agents to `terrane mcp` (13 structured compiler, Z3, catalog, Pave, and Weir tools).

## Reference

- **[[CLI Reference|CLI-Reference]]** — Every `terrane` subcommand, flag, exit code, and environment variable.
- **[[Human Spec Format (.trn.v.md)|Spec-Format]]** — Authoring `.trn.v.md` boundaries, `_plate.trn.v.md` ceilings, quantifiers, tables, fuzz properties, and executable Mermaid diagrams.
- **[[Terrane Language Reference (.trn)|Language-Reference]]** — Complete `.trn` SSA/ANF syntax, types, ownership modes, `arena_scope`, host operations, native targets, and diagnostic codes.
- **[[Standard Library & Async|Standard-Library-and-Async]]** — Capability-stratified `std/` meta-plate (**88** terranes across **21** sub-plates), structured `scope`/`join`/`race`, and deterministic simulation testing.
- **[Generated API Docs](https://terrane.westness.cc/api/)** — Searchable static HTML API documentation for all Plates and modules.

## Concepts & Internals

- **[[Compatibility & Support Policy|Compatibility-Policy]]** — Pre-1.0 experimental status, supported pre-built platforms, and verification/cryptography boundaries.

- **[[Agentic Confidence (5 Pillars)|Agentic-Confidence]]** — Why mechanical verification replaces manual code-review loops.
- **[[Terranes & Plates|Modules-and-Packages]]** — Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking.
- **[[Verification, Wasm & Native AOT|Verification-and-Wasm]]** — Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), Wasm/WASI/Component runtime, Streaming Near-Native Wasm AOT, and 4-platform native codegen.
- **[[Terrane VerifiedMark Profile|Spec-Format-Specification]]** — Conformance to [VerifiedMark Core (`verifiedmark-core/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md) + [WebAssembly Profile (`verifiedmark-wasm/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md).
- **[[Contributing & Self-Hosting|Contributing-and-Self-Hosting]]** — Bootstrapping the 100% self-hosted compiler (`Stage 0 -> Stage 1 == Stage 2`), `.wasm` compiler seeds, and PR verification gates.
