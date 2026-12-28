# Terrane

**Terrane** is an experimental (`0.x`), agent-first, 100% self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **VerifiedMark specifications (`.trn.v.md`)** declaring capabilities, contracts, resource limits, and executable examples. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + capability confinement + deterministic WebAssembly & bare-metal AOT verification** mechanically check implementations against those specs.

Try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> **Experimental Status:** Terrane (`0.x`)—including its pure-Terrane cryptography and TLS 1.3
> stack in `std/crypto` and `ext/tls`—is experimental and pre-1.0. See the
> **[Compatibility & Support Policy](https://github.com/bradwestness/terrane/wiki/Compatibility-Policy)**
> for supported platforms, stability expectations, and verification/cryptography boundaries.

> **Terminology (Terranes & Plates):** In geology, a *terrane* is a distinct crustal fragment that accretes onto a tectonic *plate* along an explicit fault boundary. In Terrane, a **terrane** (module) is a single verified `.trn` + `.trn.v.md` unit, and a **Plate** is Terrane's self-contained package/project unit (like a Rust crate or Go module)—a directory anchored by `_plate.trn.v.md` that bundles one or more terranes (plus optional views, assets, tests, or sub-plates) under a shared, monotonically enforced capability sandbox and resource ceiling. See [Terranes & Plates](https://github.com/bradwestness/terrane/wiki/Modules-and-Packages).

## How It Looks

Humans write and review readable VerifiedMark specs like [`examples/greeter/main.trn.v.md`](https://github.com/bradwestness/terrane/blob/main/examples/greeter/main.trn.v.md)—never raw `.trn` S-expressions:

````markdown
# greeter/main

Standalone CLI greeter supporting TTY-aware interactive prompts & ANSI styling via `std/io/term`
when no `NAME` argument is supplied, flags (`--help`, `--version`, `--loud`/`-l`), options
(`--greeting`/`-g`, `--count`/`-n`), `--` end-of-options, and unknown-flag validation.

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Parses CLI arguments `args`, prompts interactively on a live TTY when no `NAME` is passed
(defaulting to `"Terrane"` when piped), prints the formatted greeting, and returns `0` (or `2` on invalid flags).

- Returns `result == 0 or result == 2`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| b"-g\x00Hi\x00--loud\x00Alice" | 0 | "HI, ALICE!\n" |
| "--bogus" | 2 | "" |
````

An AI agent writes the verified implementation inside the Plate's hidden `.trn/` subfolder (`examples/greeter/.trn/main.trn`, collapsed in PR diffs via `linguist-generated=true`), while `_plate.trn.v.md` enforces its capability ceiling (``Only: `alloc, io` ``). Z3 proves the contracts, checks every table row, and compiles it into a standalone, zero-dependency executable across Linux (`x86_64`/`arm64`), macOS (`arm64`), and Windows (`x86_64`).

## Install

Install via Homebrew (macOS Apple Silicon & Linux `x86-64`/`ARM64`, includes Z3):

```bash
brew install bradwestness/tap/terrane
```

Or install the pre-built native toolchain into `~/.terrane/` (pass `TERRANE_WITH_Z3=1` to include a pinned Z3 solver):

```bash
# Linux (x86-64 / ARM64) and macOS (ARM64)
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | TERRANE_WITH_Z3=1 sh
```

```powershell
# Windows (x86-64)
$env:TERRANE_WITH_Z3 = "1"
irm https://raw.githubusercontent.com/bradwestness/terrane/main/install.ps1 | iex
```

Stay up to date anytime with `terrane upgrade` (or `terrane upgrade --rollback`).

## Quick Start

Create a verified project, prove its contracts in Z3, run it, and compile a standalone native binary (or a daemonless `17 KB FROM scratch` OCI container image):

```bash
terrane init hello_terrane && cd hello_terrane
terrane verify                                          # Z3 proofs + capability sandbox + example tables
terrane run -- Terrane                                  # Run directly
terrane build . --native -o ./hello_terrane             # Standalone zero-dependency native executable
terrane bundle . --target oci -o ./hello_terrane.oci.tar # Deterministic non-root FROM scratch OCI tarball
```

`terrane init` also writes `.mcp.json` so your AI coding agent can immediately use the built-in **MCP compiler oracle** (`terrane mcp`), and projects pulling first-party `ext/*` or `ffi/*` Plates from GHCR can check updates and OSV advisories anytime with `terrane outdated`, `terrane update`, and `terrane audit`. Follow the full 5-minute walkthrough in **[Getting Started](https://terrane.westness.cc/docs/Getting-Started.html)** (or **[Editor & LSP Setup](https://terrane.westness.cc/docs/Editor-Setup.html)** for VS Code, Neovim, Helix, and Zed).

## Explore the Examples

Browse [`examples/`](https://github.com/bradwestness/terrane/tree/main/examples) for complete, runnable applications (each with its own `README.md`):

| Example | Highlights |
| :--- | :--- |
| [`examples/greeter/`](https://github.com/bradwestness/terrane/tree/main/examples/greeter) | Interactive TTY-aware CLI with ANSI styling, flags, and `Only: alloc, io` sandbox |
| [`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes) | Dual-mode CLI + **Pave** native Terrane Wasm HATEOAS web UI + JSON REST + first-class **GraphQL** (`## GraphQL`, `schema.graphql`, `notes.http`, CEL auth & mutations) + embedded **SQLite 3.55.0** |
| [`examples/orderhub/`](https://github.com/bradwestness/terrane/tree/main/examples/orderhub) | **Weir** multi-source B2B Order Hub (HTTP + Kafka + NATS + PostgreSQL jobs/outbox + Redis L2 cache) + first-class **OData v4** (`## OData`, `metadata.csdl.xml`, `orderhub.http`, tenant RLS & writes) + `compose.yaml` & `FROM scratch` `Dockerfile` |
| [`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather) | Live Open-Meteo Pave dashboard with compile-time verified HTML views, TTL caching, and `terrane dev` hot reload |
| [`examples/skypulse/`](https://github.com/bradwestness/terrane/tree/main/examples/skypulse) | Live Bluesky Jetstream SSE + `wss://` radar console with pure-Terrane browser `.wasm` charts and an interactive **3D Word Cloud** (`ext/browser` bidirectional JS ↔ Terrane closure interop) |
| [`examples/peercall/`](https://github.com/bradwestness/terrane/tree/main/examples/peercall) | Private 1:1 **Video Call, Chat & File Drop PWA** using `ext/browser/{pwa,device}` (Service Worker, Camera/Mic, WebRTC, Files API, Notifications, Clipboard) + pure-Terrane WebSocket room signaling |
| [`examples/host_telemetry/`](https://github.com/bradwestness/terrane/tree/main/examples/host_telemetry) | **Pave Desktop** cross-platform hardware monitor (~159 KB, zero Electron) built on `ffi/pave_desktop/app`, pairing a pure Z3-verified core (flap-free hysteresis alerts, SVG sparklines, flicker-free WebView updates) with zero-dep Linux D-Bus SNI tray, hide-to-tray, WebView actions, live OS theme sync, Keychain & SQLite |
| [`examples/ruleflow/`](https://github.com/bradwestness/terrane/tree/main/examples/ruleflow) | **Weir** event-processing & per-rule `ext/rules` + Apache Kafka router with `ext/cel`, L1/L2 valve caching, unified Prometheus `/metrics` & OTLP traces, and zero-Node interactive `/simulate` Control-Plane UI |
| [`examples/mobile_notes/`](https://github.com/bradwestness/terrane/tree/main/examples/mobile_notes) | **Pave Mobile** cross-platform app (`ffi/pave_mobile/{app,device,sensors,media,storage}` + SQLite persistence) bundling to Android APK (`--target android-arm64`) and App-Store-clean iOS `XCFramework` (`--target ios-arm64`) |
| [`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot) | Full-text docs search engine importing a 131 KB zero-import **Rust** `.wasm` library (`fst` + Snowball stemmer + Okapi BM25) |
| [`benchmarks/httparena/`](https://github.com/bradwestness/terrane/tree/main/benchmarks/httparena) | 64-core [HttpArena](https://http-arena.com/) entry (`v0.15.0`): **3.82M req/s** in **63 MiB** RAM (**#1 lowest memory of 237**), **#1 overall** Async DB PostgreSQL (**405K req/s** in **62 MiB**), `160 µs` p99 at 1M RPS (`43 MiB`), `170/170` H/1.1 compliance, and `1,626/1,626` Z3 proofs |
| [`benchmarks/tfb_bench/`](https://github.com/bradwestness/terrane/tree/main/benchmarks/tfb_bench) | Multi-worker TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmark (`epoll`/`kqueue` + opt-in Linux `io_uring`) |
| [`examples/snippets/`](https://github.com/bradwestness/terrane/tree/main/examples/snippets) | Bite-sized Z3 proofs, fuzzing, structured async (`scope`/`join`/`race`), and multi-seed DST simulations |

## Documentation

### Start Here
- **[Full Documentation Portal](https://terrane.westness.cc/docs/)** — Hosted, searchable production guides for Terrane, Pave, Weir, and all **45** extension plates & **2** FFI plates (**47** GHCR-published Plates)
- **[Getting Started](https://terrane.westness.cc/docs/Getting-Started.html)** — 5-minute tutorial: install, scaffold, watch Z3 catch a bug, build native / `FROM scratch` OCI, and connect your AI agent
- **[Playground & Monograph](https://terrane.westness.cc)** — Interactive in-browser Wasm compiler + `z3.wasm` verifier with live counterexamples, split `.trn` editing, and shareable URL permalinks

### Guides
- **[Building Apps & Extensions (`plates/ext/`)](https://terrane.westness.cc/docs/Building-Apps.html)** — `## Config`/`## Services`/`## Routes`, HTTP middleware, SQL/NoSQL, `ext/cache`, `ext/jobs`, `ext/decision`, OpenTelemetry, Polyglot `.wasm`, and cross-compilation
- **[GraphQL, OData v4 & Unified `QueryPlan + CEL1`](https://terrane.westness.cc/docs/Ext-GraphQL-OData-and-API-Query.html)** — `ext/query`, `ext/graphql`, `ext/odata`, declarative `## GraphQL` / `## OData` codegen (`terrane gen`), CEL auth/RLS pushdown, zero-CDN Playgrounds, and `.http` companions
- **[Docker, Compose & OCI Images](https://terrane.westness.cc/docs/Docker-and-Containers.html)** — Daemonless `FROM scratch` OCI tarballs (`terrane bundle --target oci|oci-multi`), direct GHCR image push, `terrane gen docker`, and `terrane dev --compose`
- **[Pave Framework Family (Web · Desktop · Mobile)](https://terrane.westness.cc/docs/Pave-Web-Framework.html)** ([Monograph](https://terrane.westness.cc/pave.html)) — Agent-assisted `terrane init --pave` / `--api`, compile-time verified `views/*.{html,xml,svg}`, `~27 KB` Wasm HATEOAS, Light-DOM `<pave-*>` Web Components, OIDC, pluggable multi-pod storage & PubSub backplanes, plus **[Pave Desktop & Mobile](https://terrane.westness.cc/docs/Pave-Desktop.html)** (Linux/macOS/Windows OS WebViews + D-Bus SNI tray + Android APK + iOS `XCFramework`)
- **[Weir Event-Processing Framework](https://terrane.westness.cc/docs/Weir.html)** ([Monograph](https://terrane.westness.cc/weir.html)) — Multi-source / multi-sink `WeirHost` runtime (Kafka, AMQP, Azure Service Bus, NATS, webhooks, cron, durable `ext/jobs`) with per-worker fault isolation, custom HTTP APIs in the same binary, deterministic `ext/rules` + vendor-agnostic `ext/decision` models, `terrane init --weir`, `terrane gen weir`, and interactive `/simulate` Control-Plane UI
- **[MCP Compiler Oracle](https://terrane.westness.cc/docs/MCP-Oracle.html)** · **[Editor, Tree-sitter & LSP Setup](https://terrane.westness.cc/docs/Editor-Setup.html)** — Connect Claude Code, Cursor, VS Code, Neovim, Helix, or Zed to `terrane mcp` (13 tools) and `terrane lsp`

### Reference
- **[CLI Reference](https://terrane.westness.cc/docs/CLI-Reference.html)** — Every `terrane` command (35 subcommands, 86 flags), exit code, and environment variable
- **[Human Spec Format (`.trn.v.md`)](https://terrane.westness.cc/docs/Spec-Format.html)** — Permissions, limits, contracts, quantifiers, tables, fuzzing, and executable Mermaid diagrams
- **[Terrane Language Reference (`.trn`)](https://terrane.westness.cc/docs/Language-Reference.html)** — Canonical SSA/ANF syntax, types, ownership modes, `arena_scope`, host ops, and diagnostic codes
- **[Standard Library & Async](https://terrane.westness.cc/docs/Standard-Library-and-Async.html)** — Capability-stratified `std/` (**97** terranes / **1,049** exports across **23** sub-plates, bundled with every release), structured `scope`/`join`/`race`, and DST
- **[Generated API Reference](https://terrane.westness.cc/api/)** — Searchable static HTML API docs for all Plates

### Concepts & Internals
- **[Agentic Confidence (5 Pillars)](https://terrane.westness.cc/docs/Agentic-Confidence.html)** · **[Terranes & Plates](https://terrane.westness.cc/docs/Modules-and-Packages.html)** · **[Verification, Wasm & Native AOT](https://terrane.westness.cc/docs/Verification-and-Wasm.html)** · **[VerifiedMark `0.5` Conformance](https://terrane.westness.cc/docs/Spec-Format-Specification.html)**
- **[Compatibility & Support Policy](https://terrane.westness.cc/docs/Compatibility-Policy.html)** · **[Security & 1.0 TCB Threat Model](https://terrane.westness.cc/docs/Security-and-Threat-Model.html)** — Stability guarantees, supported platforms, continuous TCB fuzzing, and SLSA release provenance (`gh attestation verify`)
- **[Contributing & Self-Hosting](https://terrane.westness.cc/docs/Contributing-and-Self-Hosting.html)** — Building from source (`Stage 0 -> Stage 1 == Stage 2`), 12-pass `.wasm` seeds, and PR verification gates
- **[ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md)** · **[CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md)**

## Community

- **[GitHub Discussions](https://github.com/bradwestness/terrane/discussions)** — Q&A, Show & Tell, and Design RFCs
- **[Issue Tracker](https://github.com/bradwestness/terrane/issues)** — Bug reports, spec-format gaps, and feature requests
- **[Security Policy (`SECURITY.md`)](https://github.com/bradwestness/terrane/blob/main/SECURITY.md)** — Responsible disclosure, TCB boundaries, and SLSA release verification

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
