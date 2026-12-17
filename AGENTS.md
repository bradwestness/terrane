# AGENTS.md — Terrane

Guidance for AI agents and contributors working in this repository.

## Project Overview

**Terrane** is an experimental, agent-first, self-hosted systems programming language compiling verified canonical SSA/ANF modules to WebAssembly and bare-metal AOT machine code. All **12 / 12** compiler, optimizer, verification, linking, and docgen passes run from embedded bit-exact fixed-point WebAssembly seeds (`plates/compiler/.trn/bootstrap/*.wasm`), leaving only a minimal safe-Rust Wasmtime + Z3 host kernel in `crates/`.

## Repository Layout

Terrane uses **standalone Plates with local hidden `.trn/` folders** (supporting both multi-Plate `plates/<name>/` workspaces and single-Plate root repos):
- `plates/` — Self-contained Plates (`plates/std/`, `plates/compiler/`, `plates/cli/`, `plates/greeter/`, `plates/examples/`). Each Plate holds its human-authored `_plate.trn.v.md` manifest/ceiling and `<name>.trn.v.md` boundary specs at the top level, with checked-in, agent-authored implementations hidden inside a local `.trn/` subfolder (`<plate>/.trn/<name>.trn`). `plates/compiler/.trn/bootstrap/` holds the bit-exact `Stage 2 == Stage 3` fixed-point `.wasm` seeds (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`, `orchestrator`, `doc_emit`, `spec_values`, `spec_verify`, `ir_opt`), and `plates/cli/.trn/bootstrap/cli.wasm` holds the self-hosted CLI/MCP router & workspace formatter. All `**/.trn/**/*.trn` and `**/.trn/**/*.wasm` files are marked `linguist-generated=true` in `.gitattributes` so human PR reviews focus on `*.trn.v.md`.
- `crates/terrane/` — Single minimal safe-Rust native host-kernel crate (`terrane` library + `terrane` CLI/MCP binary, 7 external dependencies total):
  - `src/ir/` — Lightweight module/signature metadata, canonical `SExpr` types/formatting, and BLAKE3 content-addressed semantic graph store.
  - `src/smt/` — Minimal Z3 solver subprocess bridge + BLAKE3 `Proved` verdict cache returning structured JSON counterexamples.
  - `src/wasm/` — Embedded fixed-point `.wasm` compiler seeds, `wasmparser` validation, Cranelift AOT precompilation, and deterministic/host-confined `wasmtime` capability runtime (`io`, `clock`, `rng`, `async`/`SimChan`, `fs`, `http`, `db`, `net`).
  - `src/spec/` — Executable Markdown (`.trn.v.md`) verification harness, Plate linker, executable Plate runner/builder, `.wit` exporter, and API doc driver.
  - `src/cli/` & `src/main.rs` — Thin native I/O driver executing `plates/cli/.trn/bootstrap/cli.wasm` for CLI argv routing, workspace formatting, and JSON-RPC 2.0 MCP framing.
- `docs/` — User-facing documentation synced automatically to the GitHub Wiki via `.github/workflows/publish-wiki.yml`.
- `scripts/check-file-sizes.sh` — Zero-cost 500-line ceiling enforced on the remaining Stage-0 Rust host kernel (`crates/*/src/**/*.rs`).

## Engineering Invariants

1. **Zero `unsafe`:** `unsafe_code = "forbid"` is enforced workspace-wide.
2. **Strict Clippy & complexity hygiene:** Workspace lints enforce `clippy::all`, `clippy::pedantic`, and `clippy::cognitive_complexity` (`clippy.toml`: cognitive complexity <= 30, function lines <= 100, args <= 7), treated as errors in CI via `-D warnings`.
3. **500-line file ceiling & ratcheting Rust LOC budget:** Every `crates/*/src/**/*.rs` file must remain <= 500 lines and total Stage-0 Rust LOC must stay <= `scripts/rust-loc-budget.txt` (`./scripts/check-file-sizes.sh`). Write new compiler, CLI, protocol, and tooling logic in verified `.trn` Plates and ratchet `scripts/rust-loc-budget.txt` downward on every burn-down PR. (`plates/compiler/.trn/*.trn` passes are governed by `.trn.v.md` Wasm/Memory/Fuel budgets under `plates/compiler/_plate.trn.v.md`.)
4. **Deterministic semantics & testing:** Content hashes (BLAKE3), Wasm binary emission, fuel counts, virtual host capabilities, and SMT verification queries must be 100% deterministic across runs.
5. **Structured machine-actionable diagnostics:** Every compiler error, typed hole, and SMT counterexample must serialize cleanly to stable JSON for agent/MCP consumption.
6. **Self-hosting first:** Keep the core Terrane IR minimal and orthogonal, keep driving remaining Rust logic onto self-hosted `.trn` passes, and ensure every change to `plates/compiler/.trn/*.trn` preserves the bit-exact `Stage 2 == Stage 3` fixed point (`terrane bootstrap --check`).
7. **Spec-first workflow (`.trn.v.md` before `.trn`):** Whenever adding or changing observable behavior of a Terrane module, **update its `.trn.v.md` specification first** (contracts, capabilities, budgets, examples/scenarios) before editing `.trn`. Rely on Terrane's mechanical verification oracle (`.trn.v.md` contracts + Z3 proofs + runtime export guards + deterministic scenarios/fuzz + differential boundary tests) rather than LLM review loops. If `.trn.v.md` cannot yet express a behavioral contract, explicitly flag that spec-language gap to the user rather than silently relying on out-of-band Rust tests.
8. **Post-feature dogfooding retrospective:** After implementing any significant feature, `std` plate, or compiler/CLI capability, briefly note any rough edges, IR/spec ergonomics friction, or follow-up improvement opportunities encountered while building and dogfooding it so they can be fed back into the roadmap.

## Optional Adversarial Audit (TCB-Only / On-Demand)

Normal changes rely on Terrane's mechanical verification oracle (`terrane verify`, Z3 proofs, runtime boundary guards, differential/regression tests, and `terrane bootstrap --check`)—do **not** run multi-round LLM review loops by default. Invoke `.agents/skills/review-loop/SKILL.md` only when explicitly requested by the user or when making high-risk changes to the Trusted Computing Base (`ir_checker.trn`, `smt_vcgen.trn`, `wasm_emit.trn`, or the `crates/terrane/src/wasm/` sandbox runtime).

## Branch & Pull Request Workflow

All changes MUST land on `main` via short-lived, semantically named Pull Requests (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, `docs/<slug>`), squash-merged after required CI checks pass.

## Verification Commands

```bash
./scripts/check-file-sizes.sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --lib
cargo run --release --bin terrane -- bootstrap --check
cargo run --release --bin terrane -- test plates
cargo test --workspace
```

*(Whenever editing any pass under `plates/compiler/.trn/*.trn`, run `cargo run --release --bin terrane -- bootstrap` to refresh the bit-exact fixed-point seeds in `plates/compiler/.trn/bootstrap/*.wasm`; `cargo test` enforces zero bootstrap drift.)*
