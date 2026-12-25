# AGENTS.md — Terrane

Guidance for AI agents and contributors working in this repository.

## Project Overview

**Terrane** is a 100% self-hosted, agent-first systems programming language compiling verified canonical SSA/ANF modules to WebAssembly and bare-metal AOT machine code across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`). All five capability-scoped native toolchain binaries (`terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`) bootstrap directly from the pinned previous GitHub Release (`scripts/stage0-toolchain.lock` -> `Stage 1 == Stage 2` bit-exact), while the compact `475 KB` WebAssembly compiler seeds (`plates/compiler/.trn/bootstrap/*.wasm`) remain verified bit-exact as the architecture-neutral fallback for bringing up new CPU/OS targets.

## Repository Layout

Terrane uses **standalone Plates with local hidden `.trn/` folders** (supporting both multi-Plate `plates/<name>/` workspaces and single-Plate root repos):
- `plates/` — Self-contained Terrane Plates (`plates/std/`, `plates/ext/`, `plates/compiler/`, `plates/native/`, `plates/cli/`, `plates/tools/`, `examples/greeter/`, `examples/notes/`, `examples/weather/`, `examples/polyglot/`, `examples/snippets/`, `benchmarks/tfb_bench/`). Each Plate holds its human-authored `_plate.trn.v.md` manifest/ceiling and `<name>.trn.v.md` boundary specs at the top level, with checked-in, agent-authored implementations hidden inside a local `.trn/` subfolder (`<plate>/.trn/<name>.trn`). `plates/compiler/.trn/bootstrap/` holds the bit-exact fixed-point `.wasm` seeds (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`, `orchestrator`, `doc_emit`, `spec_values`, `spec_verify`, `ir_opt`), and `plates/cli/.trn/bootstrap/cli.wasm` holds the self-hosted CLI/MCP router & workspace formatter. All `**/.trn/**/*.trn` and `**/.trn/**/*.wasm` files are marked `linguist-generated=true` in `.gitattributes` so human PR reviews focus on `*.trn.v.md`.
- `scripts/` — Self-hosted bootstrap, verification, and CI helpers:
  - `scripts/bootstrap-stage0.sh` / `scripts/bootstrap-stage0.ps1` + `scripts/stage0-toolchain.lock` — Downloads and SHA-256-verifies pinned `vN-1` `terrane`, builds `Stage 1` -> `Stage 2` (`--no-cache`), verifies all 5 tool binaries bit-for-bit, and checks the `.wasm` compiler seeds.
  - `scripts/test-native-cli.py` — Standalone cross-platform CLI & MCP integration test suite.
  - `scripts/affected-plates.py` — Plate-DAG reverse-dependency closure & CI scope planner.
  - `scripts/check-file-sizes.sh` — Repository self-hosting hygiene gate (`plates/` complexity & Wasm/Memory/Fuel budgets are enforced natively by `terrane verify`).
  - `scripts/build-site.sh` — Static site + Wasm playground assembler.
- `docs/` — User-facing documentation (including `docs/Language-Reference.md`) synced automatically to the GitHub Wiki via `.github/workflows/publish-wiki.yml`.
- `install.sh`, `install.ps1`, `deploy/packaging/` — Ergonomic versioned `~/.terrane/` installers and Homebrew/Scoop/Winget manifest generator.

## Engineering Invariants

1. **100% self-hosted in Terrane Plates:** All compiler, optimizer, native backend, verifier, CLI, and MCP logic lives in verified `.trn` Plates (`./scripts/check-file-sizes.sh` blocks reintroducing external compiled host sources).
2. **Native complexity, capability, and resource ceilings:** Every Plate enforces its own `_plate.trn.v.md` ceilings (least-privilege `## Permissions`, `Max fn params`, `Max fn branches`, `Max loop depth`, `Max fn lines`, `Max file lines`, `Wasm size`, `Memory`, `Fuel`, `Overflow`) mechanically via `terrane verify`.
3. **Deterministic semantics & caching:** Content hashes (BLAKE3), `.trno` object & artifact caches (`.terrane/cache/`), persistent Z3 proof caches, Wasm binary emission, and native ELF64/Mach-O/PE64 binaries must be 100% deterministic across runs (`Stage 1 == Stage 2` bit-exact).
4. **Structured machine-actionable diagnostics:** Every compiler error, typed hole, VerifiedMark `0.3` report, and SMT counterexample must serialize cleanly to stable JSON for agent/MCP consumption.
5. **Self-hosting fixed point:** Every change to `plates/compiler/`, `plates/native/`, `plates/cli/`, or `plates/tools/` must preserve bit-exact `Stage 1 == Stage 2` across all 5 tool binaries (`./scripts/bootstrap-stage0.sh`) and bit-exact `.wasm` seeds (`terrane bootstrap --check`).
6. **Spec-first workflow (`.trn.v.md` before `.trn`):** Whenever adding or changing observable behavior of a Terrane module, **update its `.trn.v.md` specification first** (contracts, capabilities, budgets, examples/scenarios) before editing `.trn`. Rely on Terrane's mechanical verification oracle (`.trn.v.md` contracts + Z3 proofs + runtime export guards + deterministic scenarios/fuzz) rather than LLM review loops. If `.trn.v.md` cannot yet express a behavioral contract, explicitly flag that spec-language gap to the user.
7. **Integrated dogfooding (fix small friction inline; log big items):** Whenever you hit rough edges, IR/spec ergonomics friction, performance bottlenecks, or missing helpers while building and dogfooding a feature, **do not just list them and wait for the user to ask**:
   - **Small, clearly beneficial fixes** (e.g., cleaner diagnostics, eliminating duplication, tightening a hot helper, or fixing a linker/verifier quirk you just ran into): fold them directly into the same PR (or an immediate follow-up PR before wrapping up) and summarize what you fixed.
   - **Larger architectural ideas or trade-offs** (new subsystems, breaking changes, or multi-PR refactors): add them cleanly to `ROADMAP.md` (or ask only when a real design choice needs user input).
8. **`std` vs `ext` Layering & Anti-Duplication:** Keep `plates/std/` strictly unopinionated (primitives, wire/data codecs, OS/DST capability wrappers, and modules depended on by `compiler`/`cli`/`tools`, under `std`'s tight `<= 32 KB` Wasm ceiling) and place opinionated "90% app ergonomics" (pluggable middleware, resilience/retry policies, pre-wired HTTP clients/servers, CLI app runners, high-level storage engines) in `plates/ext/`. Layering is strictly unidirectional (`std`/toolchain never depend on `ext`; `ext` depends only on `std` and sibling `ext`). Before adding a helper or policy, check existing `std`/`ext` exports—promote shared pure primitives down to `std/core` and move opinionated wrappers up to `ext/` rather than duplicating across both (`./scripts/check-file-sizes.sh` enforces layering and flags duplicate exported signatures across `std`/`ext` in CI).

## Optional Adversarial Audit (TCB-Only / On-Demand)

Normal changes rely on Terrane's mechanical verification oracle (`terrane verify`, Z3 proofs, runtime boundary guards, `scripts/test-native-cli.py`, and `Stage 1 == Stage 2` fixed-point checks)—do **not** run multi-round LLM review loops by default. Invoke `.agents/skills/review-loop/SKILL.md` only when explicitly requested by the user or when making high-risk changes to the Trusted Computing Base (`ir_checker.trn`, `smt_vcgen.trn`, `wasm_emit.trn`, or `plates/native/`).

## Branch & Pull Request Workflow

All changes MUST land on `main` via short-lived, semantically named Pull Requests (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, `docs/<slug>`), squash-merged after required CI checks pass.

## Verification Commands

```bash
./scripts/check-file-sizes.sh
./scripts/bootstrap-stage0.sh
python3 scripts/test-native-cli.py --bin-dir .terrane/bootstrap/bin
.terrane/bootstrap/bin/terrane lint plates --profile wasm
.terrane/bootstrap/bin/terrane test plates
```

*(Whenever editing any pass under `plates/compiler/.trn/*.trn` or `plates/cli/`, run `.terrane/bootstrap/bin/terrane bootstrap` to refresh the bit-exact fixed-point seeds in `plates/compiler/.trn/bootstrap/*.wasm` and `plates/cli/.trn/bootstrap/cli.wasm`.)*
