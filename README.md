# Terrane

**Terrane** is an agent-first, 100% self-hosted systems programming language built for **agentic coding confidence**. Humans author concise **VerifiedMark specifications (`.trn.v.md`)** declaring capabilities, contracts, resource limits, and executable examples. AI coding agents synthesize the hidden canonical `.trn` implementations, and **Z3 formal proofs + capability confinement + deterministic WebAssembly & bare-metal AOT verification** mechanically check implementations against those specs.

Try the live in-browser WebAssembly compiler + `z3.wasm` workbench at **[terrane.westness.cc](https://terrane.westness.cc)** (zero backend).

> **1.0 Stability & Security Boundaries:** Terrane `1.0` freezes the core `.trn` IR, VerifiedMark
> binding, `std/` signatures, CLI, and MCP contracts under automated CI compatibility ratchets.
> See the **[Compatibility & Support Policy](https://github.com/bradwestness/terrane/wiki/Compatibility-Policy)**
> and **[Security & Threat Model](SECURITY.md)** for supported platforms and pure-Terrane
> cryptography/TLS (`std/crypto`, `ext/tls`) audit boundaries.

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

Browse the full searchable documentation portal at **[terrane.westness.cc/docs/](https://terrane.westness.cc/docs/)**, or jump straight to a section:

| Topic | Entry Point |
| :--- | :--- |
| **Start Here** | **[Getting Started (5-min Tour)](https://terrane.westness.cc/docs/Getting-Started.html)** · **[Live Browser Workbench](https://terrane.westness.cc/#playground)** · **[Editor, Tree-sitter & LSP](https://terrane.westness.cc/docs/Editor-Setup.html)** |
| **Apps & Extensions** | **[Building Apps](https://terrane.westness.cc/docs/Building-Apps.html)** · **[Extensions Directory (47 GHCR Plates)](https://terrane.westness.cc/docs/Extensions.html)** · **[GraphQL & OData v4](https://terrane.westness.cc/docs/Ext-GraphQL-OData-and-API-Query.html)** · **[Docker & OCI](https://terrane.westness.cc/docs/Docker-and-Containers.html)** |
| **Frameworks** | **[Pave (Web · Desktop · Mobile)](https://terrane.westness.cc/pave.html)** ([Docs](https://terrane.westness.cc/docs/Pave-Web-Framework.html)) · **[Weir (Event Routing, Rules & Decisions)](https://terrane.westness.cc/weir.html)** ([Docs](https://terrane.westness.cc/docs/Weir.html)) |
| **Reference** | **[Human Spec (`.trn.v.md`)](https://terrane.westness.cc/docs/Spec-Format.html)** · **[Language (`.trn`)](https://terrane.westness.cc/docs/Language-Reference.html)** · **[CLI Reference](https://terrane.westness.cc/docs/CLI-Reference.html)** · **[Stdlib (97 Modules)](https://terrane.westness.cc/docs/Standard-Library-and-Async.html)** · **[API Docs](https://terrane.westness.cc/api/)** |
| **Agents & MCP** | **[MCP Compiler Oracle (`terrane mcp`)](https://terrane.westness.cc/docs/MCP-Oracle.html)** · **[Agentic Confidence (5 Pillars)](https://terrane.westness.cc/docs/Agentic-Confidence.html)** |
| **Security & Governance** | **[1.0 Compatibility Policy](https://terrane.westness.cc/docs/Compatibility-Policy.html)** · **[Security & TCB Threat Model](https://terrane.westness.cc/docs/Security-and-Threat-Model.html)** · **[Contributing & Self-Hosting](https://terrane.westness.cc/docs/Contributing-and-Self-Hosting.html)** · **[ROADMAP](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md)** · **[CHANGELOG](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md)** |

## Community

- **[GitHub Discussions](https://github.com/bradwestness/terrane/discussions)** — Q&A, Show & Tell, and Design RFCs
- **[Issue Tracker](https://github.com/bradwestness/terrane/issues)** — Bug reports, spec-format gaps, and feature requests
- **[Security Policy (`SECURITY.md`)](https://github.com/bradwestness/terrane/blob/main/SECURITY.md)** — Responsible disclosure, TCB boundaries, and SLSA release verification

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
