# MCP Compiler Oracle (`terrane mcp`)

Terrane ships a built-in **Model Context Protocol (MCP)** server (`terrane-mcp`, launched via `terrane mcp`) over JSON-RPC 2.0 stdio. Instead of scraping human terminal text, AI coding agents query Terrane's BLAKE3 semantic graph, static checker, Z3 prover, VerifiedMark verifier, and standard library catalog directly as structured JSON.

---

## Quick Setup

Projects created with `terrane init` automatically include a ready-to-use `.mcp.json` at the repository root:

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

### Editor & Agent Configuration

- **Claude Code / Cursor / Windsurf / Antigravity:** Auto-detect `.mcp.json` in the project root, or add the same `terrane` entry to your global MCP config (`~/.claude.json`, `.cursor/mcp.json`, or workspace MCP settings). If `~/.terrane/bin` is not on your GUI editor's `PATH`, set `"command"` to the full path (e.g. `"/home/<user>/.terrane/bin/terrane"`).
- **VS Code (Copilot / MCP):** Add to `.vscode/mcp.json`:
  ```json
  {
    "servers": {
      "terrane": {
        "type": "stdio",
        "command": "terrane",
        "args": ["mcp"]
      }
    }
  }
  ```
- **Manual / Custom Agent Harness:** Spawn `terrane mcp` and exchange standard newline-delimited JSON-RPC 2.0 MCP frames over `stdin`/`stdout`.

---

## Available Tools (13 Tools)

| Tool | Purpose |
| :--- | :--- |
| `terrane_graph_put` | Upsert a full `(module ...)` or single `(fn ...)` node into the BLAKE3 semantic graph; returns changed/unchanged hashes and transitively invalidated callers. |
| `terrane_graph_snapshot` | Inspect the current content-addressed DAG, root hash, effects, contracts, and call edges. |
| `terrane_check` | Run type, ownership (`val`/`mv`/`mut`/`ref`), region, and capability checks; returns structured diagnostics and typed-hole contexts (`expected_type`, `available_effects`, `bindings_in_scope`). |
| `terrane_prove` | Run Z3 SMT verification on the active graph (optional `smt_mode`: `"unbounded"`, `"checked"`, or `"bv"`) and return per-obligation verdicts + concrete JSON counterexamples. |
| `terrane_prove_fn` | Read a `.trn` file from disk and Z3-prove a single function (`function`) or subset (`functions`) using the BLAKE3 proof cache (optional `smt_mode`, `no_cache`). |
| `terrane_verify_spec` | Verify the active graph against an inline `.trn.v.md` boundary (capabilities, anti-cheat Z3 contracts with optional `smt_mode`, Wasm budgets, and scenarios). |
| `terrane_verify_file` | Verify a `.trn.v.md` spec file on disk (auto-resolving `.trn/<stem>.trn` and Plate dependencies via sibling `terrane-verify`) and return structured JSON verification evidence. |
| `terrane_run` | Compile the active graph natively via sibling `terrane-build` and execute an exported function deterministically. |
| `terrane_std_catalog` | Query verified `plates/std/`, `plates/ext/`, and `plates/ffi/` modules (`scope`: `"std"` \| `"ext"` \| `"ffi"` \| `"all"`), exported signatures, required capabilities, and `## Guidance` agent steering using a case-insensitive topic `filter` across namespaces, summaries, and guidance. |
| `terrane_weir_validate` | Parse and structurally validate a Mermaid Weir topology (`topology_md` or `path`) against Signal/Valve/Stock/Sink/DLQ, mandatory `==>` DLQ, damping cycle, and `## Permissions` rules, returning actionable `fix_hint`s. |
| `terrane_weir_simulate` | Run a deterministic offline burst simulation over a Mermaid Weir topology (`topology_md` or `path`, optional `ticks`, `inflow`) and report per-stock `peak_util_bps`, `dlq_shed_bps`, `total_gate_flips`, and `conserved` before generating code. |
| `terrane_pave_plan` | Generate a deterministic Pave web/API architecture blueprint (`permissions`, `dependencies`, `middleware_order`, `routes`, `env_secrets`, `gen_commands`) from interview options (`mode`, `db`, `auth`, `cache`, `realtime`, `otel`, `cel_authz`, `browser_wasm`). |
| `terrane_pave_audit` | Audit a Pave project directory on disk (`path`) for least-privilege permissions, DB/auth capability alignment, `/healthz`+`/readyz`+`/metrics` ops routes, CSRF coverage on cookie-auth mutations, hardcoded secret leaks, and `ext/pave/testing` coverage. |

---

## Recommended Human + Agent Loop

1. **Human authors the boundary:** Write or update `<module>.trn.v.md` (and `_plate.trn.v.md` permissions/limits).
2. **Agent discovers libraries & steering:** Agent calls `terrane_std_catalog` with `scope: "all"` (or `"std"` / `"ext"` / `"ffi"`) and a topic `filter` (e.g. `"http"`, `"oauth"`, `"postgres"`, `"kafka"`, `"cel"`, `"ffi"`) to inspect verified signatures, required capabilities, and `## Guidance` pit-of-success rules (preferred entrypoints, `arena_scope` lifetime rules, and anti-patterns) before writing code.
3. **Agent synthesizes with typed holes:** Agent submits an initial skeleton (optionally containing `(hole ?body)`) via `terrane_graph_put`, then calls `terrane_check` to inspect expected hole types and bindings in scope.
4. **Agent iterates on Z3 counterexamples:** Agent patches functions via `terrane_graph_put` and calls `terrane_prove` / `terrane_prove_fn` until every obligation is `proved`.
5. **Mechanical gate:** Agent writes `.trn/<module>.trn` and runs `terrane_verify_file` until capabilities, anti-cheat Z3 proofs, Wasm budgets, example tables, and fuzz scenarios all pass.
6. **Human reviews only the spec:** `.trn/**` is marked `linguist-generated=true` in `.gitattributes`, so PR reviews stay focused on `.trn.v.md`.

## Related Docs

- [[Getting Started|Getting-Started]] — 5-minute project walkthrough
- [[Human Spec Format (.trn.v.md)|Spec-Format]] — Writing clear specs for agents to satisfy
- [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] — How Terrane's mechanical gates replace manual code review
