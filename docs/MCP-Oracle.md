# MCP Compiler Oracle (`terrane mcp`)

Terrane exposes its semantic graph store, static checker, Z3 prover, spec verifier, standard library catalog, and bare-metal runner over **JSON-RPC 2.0 stdio MCP** (`terrane-mcp`) so AI coding agents can treat the compiler as an interactive co-processor instead of parsing ANSI text from stdout.

## Starting the Server

```bash
terrane mcp
```

## Available Tools (9 Tools)

| Tool | Description |
| :--- | :--- |
| `terrane_graph_put` | Upsert a full `(module ...)` or single `(fn ...)` node into the BLAKE3 semantic graph; returns changed/unchanged hashes and transitively invalidated callers. |
| `terrane_graph_snapshot` | Inspect the current content-addressed DAG, root hash, effects, contracts, and call edges. |
| `terrane_check` | Run type, ownership, region, and capability checks; returns structured diagnostics and typed-hole contexts (`expected_type`, `available_effects`, `bindings_in_scope`). |
| `terrane_prove` | Run Z3 SMT verification on the active graph (optional `smt_mode`: `"unbounded"`, `"checked"`, or `"bv"`) and return per-obligation verdicts + concrete JSON counterexamples. |
| `terrane_prove_fn` | Read a `.trn` file from disk and Z3-prove a single function (`function`) or subset (`functions`) using the BLAKE3 proof cache (optional `smt_mode`, `no_cache`). |
| `terrane_verify_spec` | Verify the active graph against an inline `.trn.v.md` boundary (capabilities, anti-cheat Z3 contracts with optional `smt_mode`, Wasm budgets, and scenarios). |
| `terrane_verify_file` | Verify a `.trn.v.md` spec file on disk (auto-resolving `.trn/<stem>.trn` and Plate dependencies via sibling `terrane-verify`) and return structured JSON verification results. |
| `terrane_run` | Compile the active graph natively via sibling `terrane-build` and execute an exported function deterministically. |
| `terrane_std_catalog` | Browse verified `plates/std/` modules, exported signatures, and required capability effects. |

## Typical Agent Loop

1. Human provides a `.trn.v.md` boundary file.
2. Agent submits an initial skeleton (optionally with `(hole ?body)`) via `terrane_graph_put`.
3. Agent calls `terrane_check` to inspect expected hole types & bindings, patches functions atomically with `terrane_graph_put`, and iterates against `terrane_prove` counterexamples.
4. Agent calls `terrane_verify_spec` or `terrane_verify_file` until capabilities, Z3 proofs, budgets, and seeded scenarios all pass.
