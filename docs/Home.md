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
- **[Flagship Examples](https://github.com/bradwestness/terrane/tree/main/examples)** — Runnable apps from a 730-byte CLI (`greeter`) to an SQLite + OIDC + Pave Wasm + GraphQL app (`notes`), multi-source Weir + OData v4 B2B Order Hub (`orderhub`), zero-Electron Pave Desktop hardware monitor (`host_telemetry`), Weir + Kafka Z3-verified rules engine (`ruleflow`), live weather dashboard (`weather`), Rust FST + BM25 polyglot search (`polyglot`), and live Bluesky Jetstream radar + Three.js 3D word cloud (`skypulse`).
- **[Live Browser Playground](https://terrane.westness.cc)** — Try the WebAssembly compiler + `z3.wasm` verifier in your browser with zero install.
- **[GitHub Discussions](https://github.com/bradwestness/terrane/discussions)** — Q&A, Show & Tell, and Design RFCs.

## Guides

- **[[Building Apps & Extensions|Building-Apps]]** — Architecture overview for `plates/ext/`, declarative `## Config`/`## Services`/`## Routes`/`## Grpc`, Polyglot `.wasm` imports, and cross-compilation.
- **[[Docker, Compose & OCI Images|Docker-and-Containers]]** — Daemonless `FROM scratch` OCI image tarballs (`terrane bundle --target oci|oci-multi`), direct registry push (`terrane plate push --image`), `Dockerfile` + `compose.yaml` codegen (`terrane gen docker`), and local hot-reload with backing containers (`terrane dev --compose`).
- **[[Extensions (`plates/ext/` & `ffi/`)|Extensions]]** — Consumer usage guides covering **45** first-party extension plates & **2** FFI plates (**47** GHCR-published Plates): [[HTTP, TLS 1.3 & gRPC|Ext-HTTP-TLS-and-gRPC]], [[GraphQL, OData v4 & QueryPlan|Ext-GraphQL-OData-and-API-Query]], [[Auth, Identity & CEL|Ext-Auth-and-CEL]], [[SQL Databases & Storage|Ext-Relational-Databases-and-Storage]], [[Hybrid L1/L2 Cache & Backplane|Ext-Cache]], [[Durable Job Queues & Outbox|Ext-Jobs]], [[Probabilistic Decision Models|Ext-Decision]], [[Azure Service Bus|Ext-ServiceBus]], [[NoSQL, Analytics, Search & S3|Ext-NoSQL-Analytics-Search-and-S3]], [[Messaging & Streaming|Ext-Messaging-and-Streaming]], [[Browser Wasm & Web APIs|Ext-Browser-Wasm]], [[Host, Config, CLI & OTel|Ext-Host-Config-CLI-and-Observability]], and [[XML, Testcontainers, Bench & FFI|Ext-XML-Testcontainers-Bench-and-FFI]].
- **[[Pave Framework Family|Pave-Web-Framework]]** — Three paved paths over one Z3-verified `Only: alloc` core ([Pave Family Monograph](https://terrane.westness.cc/pave.html)): **Pave (Web)** (`terrane init --pave`/`--api` + `pave-architect` skill, [[Routing & Controllers|Pave-Routing-and-Requests]], [[Views & Layouts|Pave-Views-and-Templates]], [[Static Assets|Pave-Assets-and-Static-Files]], [[HATEOAS & Browser Wasm|Pave-HATEOAS-and-Browser-Wasm]], [[Forms & Flash|Pave-Forms-Data-Binding-and-Flash]], [[Auth, CSRF & Policies|Pave-Auth-Security-and-Policies]], [[Real-Time SSE/WS & PubSub|Pave-Realtime-SSE-and-WebSockets]], [[Persistence, Ops & Testing|Pave-Data-Persistence-Observability-and-Testing]]), **[[Pave Desktop|Pave-Desktop]]** (Linux/macOS/Windows OS WebViews + zero-dep D-Bus SNI tray + embedded icons + `terrane bundle`/`install`), and **[[Pave Mobile|Pave-Desktop]]** (Android Gradle/Kotlin APK + App-Store-clean iOS `XCFramework`/Swift `WKWebView` + least-privilege `Device:` capabilities + framework-agnostic shell overlays).
- **[[Weir Event-Processing Framework|Weir]]** — Verified multi-source / multi-sink event-processing, background worker, and rules/decision-model framework ([Weir Monograph](https://terrane.westness.cc/weir.html)): [[Overview & Quick Start|Weir]], [[Sources, Sinks & Fault Isolation|Weir-Sources-Sinks-and-Fault-Isolation]], [[Valves, Rules, Decisions & Caching|Weir-Valves-Rules-Decisions-and-Caching]], and [[Topologies, Simulation & Production Ops|Weir-Topologies-Simulation-and-Ops]].
- **[[MCP Compiler Oracle|MCP-Oracle]]** — Wire Claude Code, Cursor, VS Code, or custom agents to `terrane mcp` (13 structured compiler, Z3, catalog, Pave, and Weir tools).
- **[[Editor, Tree-sitter & LSP Setup|Editor-Setup]]** — Configure `terrane-vscode` (VS Code / Open VSX), `tree-sitter-terrane` (Neovim, Helix, Zed), `terrane lsp`, and GitHub Linguist diff collapsing.

## Reference

- **[[CLI Reference|CLI-Reference]]** — Every `terrane` subcommand, flag, exit code, and environment variable.
- **[[Human Spec Format (.trn.v.md)|Spec-Format]]** — Authoring `.trn.v.md` boundaries, `_plate.trn.v.md` ceilings, quantifiers, tables, fuzz properties, and executable Mermaid diagrams.
- **[[Terrane Language Reference (.trn)|Language-Reference]]** — Complete `.trn` SSA/ANF syntax, types, ownership modes, `arena_scope`, host operations, native targets, and diagnostic codes.
- **[[Standard Library & Async|Standard-Library-and-Async]]** — Capability-stratified `std/` meta-plate (**97** terranes / **1,049** exports across **23** sub-plates), structured `scope`/`join`/`race`, and deterministic simulation testing.
- **[Generated API Docs](https://terrane.westness.cc/api/)** — Searchable static HTML API documentation for all Plates and modules.

## Concepts & Internals

- **[[Compatibility & Support Policy|Compatibility-Policy]]** — 1.0 stability freeze, intentional non-goals, automated compatibility ratchet, and supported pre-built platforms.
- **[[Security & 1.0 TCB Threat Model|Security-and-Threat-Model]]** — What `terrane verify` proves vs. runtime/TCB assumptions, continuous differential/parser fuzzing, crypto audit status, and SLSA release verification.

- **[[Agentic Confidence (5 Pillars)|Agentic-Confidence]]** — Why mechanical verification replaces manual code-review loops.
- **[[Terranes & Plates|Modules-and-Packages]]** — Standalone Plate layout, BLAKE3 Merkle pinning, capability attenuation, and tree-shaking.
- **[[Verification, Wasm & Native AOT|Verification-and-Wasm]]** — Z3 SMT encoding (`unbounded`/`checked`/`bv` + Array theory), Wasm/WASI/Component runtime, Streaming Near-Native Wasm AOT, and 4-platform native codegen.
- **[[Terrane VerifiedMark Profile|Spec-Format-Specification]]** — Conformance to [VerifiedMark Core (`verifiedmark-core/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md) + [WebAssembly Profile (`verifiedmark-wasm/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md).
- **[[Contributing & Self-Hosting|Contributing-and-Self-Hosting]]** — Bootstrapping the 100% self-hosted compiler (`Stage 0 -> Stage 1 == Stage 2`), `.wasm` compiler seeds, and PR verification gates.
