# AGENTS.md — Terrane

Guidance for AI agents and contributors working in this repository.

## Project Overview

**Terrane** is an experimental, agent-first systems programming language written in pure safe Rust (Stage 0) that compiles verified canonical SSA/ANF modules to WebAssembly and bare-metal AOT machine code, with a long-term goal of **incremental component-by-component self-hosting** via the Wasm Component Model.

## Repository Layout

- `crates/terrane-ir/` — Core AST, S-expr parser, canonical formatter, and BLAKE3 content-addressed semantic graph store.
- `crates/terrane-check/` — Type, ownership mode (`val`/`mv`/`mut`/`ref`), region, and effect/capability checker with typed-hole queries and structured JSON diagnostics.
- `crates/terrane-smt/` — Verification-condition generator emitting SMT-LIB2 and invoking `z3` for formal contract proofs and minimal JSON counterexamples.
- `crates/terrane-wasm/` — Direct WebAssembly binary encoder (`wasm-encoder`), validator (`wasmparser`), and embedded `wasmtime` deterministic capability runner, fuel profiler, and Cranelift AOT precompiler.
- `crates/terrane-spec/` — Executable Markdown (`.trn.md`) parser, `.wit` world exporter, and end-to-end verifier (capabilities, anti-cheat Z3 contracts, Wasm/fuel/arena budgets, scenarios, seeded simulations & executable Mermaid diagrams).
- `crates/terrane-cli/` — `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.
- `specs/` — Executable Markdown (`.trn.md`) boundary specs verified against `examples/`, `std/`, and `compiler/`.
- `docs/` — User-facing documentation synced automatically to the GitHub Wiki via `.github/workflows/publish-wiki.yml`.
- `examples/` — Sample `.trn` programs covering verified math, arena linear memory, and capability-gated host effects.
- `scripts/check-file-sizes.sh` — Enforces a strict 500-line ceiling across all Rust source files.

## Engineering Invariants

1. **Zero `unsafe`:** `unsafe_code = "forbid"` is enforced workspace-wide.
2. **Strict Clippy & complexity hygiene:** Workspace lints enforce `clippy::all`, `clippy::pedantic`, and `clippy::cognitive_complexity` (`clippy.toml`: cognitive complexity <= 30, function lines <= 100, args <= 7), treated as errors in CI via `-D warnings`.
3. **500-line file ceiling:** Every `crates/*/src/**/*.rs` file must remain <= 500 lines (`./scripts/check-file-sizes.sh`). Decompose genuinely by responsibility rather than mechanical splitting.
4. **Deterministic semantics & testing:** Content hashes (BLAKE3), Wasm binary emission, fuel counts, virtual host capabilities, and SMT verification queries must be 100% deterministic across runs.
5. **Structured machine-actionable diagnostics:** Every compiler error, typed hole, and SMT counterexample must serialize cleanly to stable JSON for agent/MCP consumption.
6. **Self-hosting readiness:** Keep the core Terrane IR minimal, orthogonal, and free of syntax sugar so future compiler passes can be rewritten in Terrane itself and hot-swapped as Wasm components.
7. **Spec-first workflow (`.trn.md` before `.trn`):** Whenever adding or changing observable behavior of a Terrane module, **update its `.trn.md` specification first** (contracts, capabilities, budgets, examples/scenarios) before editing `.trn`. If `.trn.md` cannot yet express a behavioral contract (e.g., `bytes`/string inputs, enum values, or multi-pass fixture scenarios), **explicitly flag that spec-language gap to the user before editing `.trn`** rather than silently relying on out-of-band Rust tests.

## Convergent Adversarial Review (`review-loop`)

Before committing or pushing any non-trivial compiler pass, soundness/checker change, SMT encoding update, Wasm codegen change, or MCP protocol addition:

1. Run `.agents/skills/review-loop/SKILL.md` via `run_workflow` using `.agents/skills/review-loop/scripts/review_loop.py` scoped to the changed files (`min_severity="high"`, `max_rounds=4`).
2. Fix every verified `critical`/`high` finding and add deterministic regression tests before committing.
3. Skip `review-loop` only for trivial docs/changelog/typo edits.

## Branch & Pull Request Workflow

All changes after the initial bootstrap commit MUST land on `main` via short-lived, semantically named Pull Requests (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, `docs/<slug>`), squash-merged after required CI checks pass.

## Verification Commands

```bash
./scripts/check-file-sizes.sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --lib
cargo test --workspace
```

*(Whenever editing any pass under `compiler/*.trn`, run `cargo run --release --bin terrane -- bootstrap` to refresh the bit-exact fixed-point seeds in `compiler/bootstrap/*.wasm`; `cargo test` enforces zero bootstrap drift.)*
