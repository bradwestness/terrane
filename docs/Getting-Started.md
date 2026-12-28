# Getting Started

Go from zero to a Z3-verified, standalone native Terrane binary in five minutes — and see how humans and AI coding agents collaborate around VerifiedMark specs (`.trn.v.md`).

---

## 1. Install Terrane

Install via Homebrew on macOS (Apple Silicon) or Linux (`x86-64`/`ARM64`) — includes [`z3`](https://github.com/Z3Prover/z3) automatically:

```bash
brew install bradwestness/tap/terrane
```

Or install the pre-built native toolchain into `~/.terrane/` (SHA-256 verified against `SHA256SUMS.txt`). Pass `TERRANE_WITH_Z3=1` if you don't already have `z3` installed:

```bash
# Linux (x86-64 / ARM64) and macOS (ARM64)
curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | TERRANE_WITH_Z3=1 sh
```

```powershell
# Windows (x86-64, installs into %LOCALAPPDATA%\terrane)
$env:TERRANE_WITH_Z3 = "1"
irm https://raw.githubusercontent.com/bradwestness/terrane/main/install.ps1 | iex
```

Verify the installation:

```bash
terrane --version
```

*(Want to hack on the compiler or bootstrap from source? See [[Contributing & Self-Hosting|Contributing-and-Self-Hosting]].)*

---

## 2. Create Your First Project (Your First Plate)

A **Plate** is Terrane's self-contained package/project unit (like a Rust crate or Go module): a directory anchored by `_plate.trn.v.md` that bundles verified modules (*terranes*), tests, and optional views/assets under one capability sandbox and resource ceiling.

Scaffold a new capability-confined Terrane Plate:

```bash
terrane init hello_terrane
cd hello_terrane
```

This creates a clean project layout separating **human-authored specs** at the top level from **agent-authored implementations** in `.trn/`:

```text
hello_terrane/
├── _plate.trn.v.md          # Capability sandbox (Only: alloc, io) + size/memory/fuel limits
├── main.trn.v.md            # Human-readable contract & example tables
├── .trn/
│   └── main.trn             # Verified canonical implementation (collapsed in Git diffs)
├── .mcp.json                # Pre-wired MCP compiler oracle config for AI coding agents
├── AGENTS.md                # Agent workflow instructions
├── .gitattributes           # Marks .trn/** as linguist-generated=true
└── .github/workflows/ci.yml # Ready-to-run CI verification workflow
```

Open `main.trn.v.md` — this is the boundary humans write and review:

```markdown
### `clamp_score(value: int, lo: int, hi: int) -> int`

Clamps `value` into the inclusive range `[lo, hi]`.

- Given `lo <= hi`
- Returns `lo <= result <= hi`

| value | lo | hi | returns |
| --- | --- | --- | --- |
| 50 | 0 | 100 | 50 |
| -5 | 0 | 100 | 0 |
| 150 | 0 | 100 | 100 |
```

And `_plate.trn.v.md` enforces its security ceiling (`Only: alloc, io`, `Wasm size: <= 16 KB`, `Overflow: checked`). No module inside this Plate can touch the network or filesystem, even if an AI agent tries.

---

## 3. Verify & Run

Run the full verification pipeline — static type/ownership check, capability confinement, Z3 formal proofs, `.wasm` budget check, and executable example tables:

```bash
terrane verify
```

```text
  [OK] ./main.trn.v.md (4/4 proofs, 291 B wasm)
verify dir ok: 1/1 spec(s) passed
```

Now run it directly (pass program arguments after `--`):

```bash
terrane run -- Terrane
# Hello, Terrane!
```

---

## 4. Watch Z3 Catch a Bug

To see why Terrane lets you trust agent-written code without reading `.trn` bodies, introduce a subtle bug in `.trn/main.trn` by removing the upper-bound clamp `(if (gt value hi) (then (ret hi)))`, then re-verify:

```bash
terrane verify main.trn.v.md
```

```text
verify failed: main.trn.v.md (2/3 proved): proof failed in clamp_score (postcondition, line 3:184)
```

Even before running any test table, Z3 mathematically disproves `result <= hi`. Put that line back and `terrane verify` goes right back to `4/4 proofs`.

*(Pass `--json` to `terrane verify` or `terrane prove` to see structured counterexamples — the exact same JSON feed AI agents receive through `terrane mcp`.)*

---

## 5. Build a Standalone Native Executable — or a 17 KB Container

Compile your verified Plate into a zero-dependency native executable:

```bash
terrane build . --native -o ./hello_terrane
./hello_terrane Alice
```

```text
native emit ok: ./hello_terrane (730 bytes)
Hello, Alice!
```

Cross-compile from any OS to Linux (`x86_64`/`arm64`), macOS (`arm64`), or Windows (`x86_64`) with a single flag:

```bash
terrane build . --target macos-arm64 -o ./hello_terrane-macos
terrane build . --target windows-x86_64 -o ./hello_terrane.exe
```

Package a deterministic, non-root (`65532:65532`) `FROM scratch` OCI container tarball with **no Docker daemon required** (`docker load -i` / `podman load -i`), or emit a portable WebAssembly module / Component:

```bash
terrane bundle . --target oci -o ./hello_terrane.oci.tar
terrane build . -o ./hello_terrane.wasm
terrane build . --component -o ./hello_terrane.component.wasm
```

---

## 6. Connect Your AI Coding Agent & Editor

`terrane init` already wrote `.mcp.json` in your project root:

```json
{
  "mcpServers": {
    "terrane": {
      "command": "terrane",
      "args": ["mcp"]
    }
  }
}
```

With the MCP oracle connected, your workflow is simple:
1. **You** edit `main.trn.v.md` (add a new function signature, contract, capability ceiling, or example table).
2. **Your AI agent** implements or updates `.trn/main.trn` and iterates against `terrane_check`, `terrane_prove`, and `terrane_verify_file` until every Z3 proof and scenario passes.
3. **You** review the `.trn.v.md` diff and ship.

For IDE diagnostics, hover signatures, and syntax highlighting for `.trn`, `.trn.v.md`, and Pave HTML views, configure `terrane lsp` via `terrane-vscode` or `tree-sitter-terrane` — see [[Editor, Tree-sitter & LSP Setup|Editor-Setup]] and [[MCP Compiler Oracle|MCP-Oracle]].

When your project uses first-party `ext/*` or `ffi/*` Plates from GHCR, keep them patched out-of-band (with fail-closed capability-widening guards and OSV advisory checks) without waiting for a compiler upgrade:

```bash
terrane outdated
terrane update
terrane audit
```

---

## Where to Go Next

- **Browse real apps in [`examples/`](https://github.com/bradwestness/terrane/tree/main/examples):**
  - [`examples/greeter/`](https://github.com/bradwestness/terrane/tree/main/examples/greeter) — TTY-aware interactive CLI with flags and ANSI styling
  - [`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes) — Dual-mode CLI + Pave native Wasm HATEOAS web UI + REST + first-class GraphQL (`## GraphQL`, `schema.graphql`, `notes.http`) + embedded SQLite 3.55.0
  - [`examples/orderhub/`](https://github.com/bradwestness/terrane/tree/main/examples/orderhub) — Multi-source Weir B2B Order Hub (HTTP, Kafka, NATS, PostgreSQL jobs/outbox, Redis) + first-class OData v4 (`## OData`, `metadata.csdl.xml`, `orderhub.http`) + `compose.yaml` & `FROM scratch` `Dockerfile`
  - [`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather) — Live Open-Meteo Pave dashboard with TTL caching and `terrane dev` hot reload
  - [`examples/polyglot/`](https://github.com/bradwestness/terrane/tree/main/examples/polyglot) — Real-world Rust FST + Snowball stemmer + Okapi BM25 search engine imported as a zero-import `.wasm` library
- **Deepen your knowledge:**
  - [[Building Apps & Extensions|Building-Apps]] — Config, secrets, lifecycle, SQLite, HTTP middleware, OpenTelemetry, and Polyglot `.wasm`
  - [[GraphQL, OData v4 & QueryPlan|Ext-GraphQL-OData-and-API-Query]] — Declarative `## GraphQL` / `## OData` codegen, CEL auth/RLS pushdown, Playgrounds, and `.http` companions
  - [[Docker, Compose & OCI Images|Docker-and-Containers]] — Daemonless `FROM scratch` OCI bundles, `terrane gen docker`, and `terrane dev --compose`
  - [[Pave Web Framework|Pave-Web-Framework]] · [[Weir Event-Processing Framework|Weir]] — Full-stack Web/Desktop/Mobile apps and fault-isolated multi-source event pipelines
  - [[Human Spec Format (.trn.v.md)|Spec-Format]] · [[CLI Reference|CLI-Reference]] · [[Security & 1.0 TCB Threat Model|Security-and-Threat-Model]]
- **Join the community:** Ask questions, share Plates, or propose RFCs in **[GitHub Discussions](https://github.com/bradwestness/terrane/discussions)**, or try Z3 counterexamples live in the **[Browser Playground](https://terrane.westness.cc)** with zero install.
