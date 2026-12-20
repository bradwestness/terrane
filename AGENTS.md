# AGENTS.md — Terrane

Guidance for AI agents and contributors working in this repository.

## Project Overview

**Terrane** is a 100% self-hosted, **zero-Rust** (`0` LOC Rust), agent-first systems programming language compiling verified canonical SSA/ANF modules to WebAssembly and bare-metal AOT machine code across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`). All five capability-scoped native toolchain binaries (`terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`) bootstrap directly from the pinned previous GitHub Release (`scripts/stage0-toolchain.lock` -> `Stage 1 == Stage 2` bit-exact), while the compact `475 KB` WebAssembly compiler seeds (`plates/compiler/.trn/bootstrap/*.wasm`) remain verified bit-exact as the architecture-neutral fallback for bringing up new CPU/OS targets.

## Repository Layout

Terrane uses **standalone Plates with local hidden `.trn/` folders** (supporting both multi-Plate `plates/<name>/` workspaces and single-Plate root repos):
- `plates/` — Self-contained Terrane Plates (`plates/std/`, `plates/compiler/`, `plates/native/`, `plates/cli/`, `plates/tools/`, `plates/greeter/`, `plates/examples/`, `plates/orders_api/`, `plates/htmx/`, `plates/payments/`). Each Plate holds its human-authored `_plate.trn.v.md` manifest/ceiling and `<name>.trn.v.md` boundary specs at the top level, with checked-in, agent-authored implementations hidden inside a local `.trn/` subfolder (`<plate>/.trn/<name>.trn`). `plates/compiler/.trn/bootstrap/` holds the bit-exact fixed-point `.wasm` seeds (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`, `orchestrator`, `doc_emit`, `spec_values`, `spec_verify`, `ir_opt`), and `plates/cli/.trn/bootstrap/cli.wasm` holds the self-hosted CLI/MCP router & workspace formatter. All `**/.trn/**/*.trn` and `**/.trn/**/*.wasm` files are marked `linguist-generated=true` in `.gitattributes` so human PR reviews focus on `*.trn.v.md`.
- `scripts/` — Zero-Rust bootstrap, verification, and CI helpers:
  - `scripts/bootstrap-stage0.sh` / `scripts/bootstrap-stage0.ps1` + `scripts/stage0-toolchain.lock` — Downloads and SHA-256-verifies pinned `vN-1` `terrane`, builds `Stage 1` -> `Stage 2` (`--no-cache`), verifies all 5 tool binaries bit-for-bit, and checks the `.wasm` compiler seeds.
  - `scripts/test-native-cli.py` — Standalone cross-platform CLI & MCP integration test suite (zero Rust).
  - `scripts/affected-plates.py` — Plate-DAG reverse-dependency closure & CI scope planner.
  - `scripts/check-file-sizes.sh` + `scripts/rust-loc-budget.txt` (`0`) — Enforces `0` LOC Rust across the repository (`plates/` complexity & Wasm/Memory/Fuel budgets are enforced natively by `terrane verify`).
  - `scripts/build-site.sh` — Zero-Rust static site + Wasm playground assembler.
- `docs/` — User-facing documentation synced automatically to the GitHub Wiki via `.github/workflows/publish-wiki.yml`.
- `install.sh`, `install.ps1`, `deploy/packaging/` — Ergonomic versioned `~/.terrane/` installers and Homebrew/Scoop/Winget manifest generator.

## Engineering Invariants

1. **Zero Rust (`0` LOC):** `scripts/check-file-sizes.sh` enforces `0` Rust files (`scripts/rust-loc-budget.txt == 0`). All compiler, optimizer, native backend, verifier, CLI, and MCP logic lives in verified `.trn` Plates.
2. **Native complexity, capability, and resource ceilings:** Every Plate enforces its own `_plate.trn.v.md` ceilings (least-privilege `## Permissions`, `Max fn params`, `Max fn branches`, `Max loop depth`, `Max fn lines`, `Max file lines`, `Wasm size`, `Memory`, `Fuel`, `Overflow`) mechanically via `terrane verify`.
3. **Deterministic semantics & caching:** Content hashes (BLAKE3), `.trno` object & artifact caches (`.terrane/cache/`), persistent Z3 proof caches, Wasm binary emission, and native ELF64/Mach-O/PE64 binaries must be 100% deterministic across runs (`Stage 1 == Stage 2` bit-exact).
4. **Structured machine-actionable diagnostics:** Every compiler error, typed hole, VerifiedMark `0.3` report, and SMT counterexample must serialize cleanly to stable JSON for agent/MCP consumption.
5. **Self-hosting fixed point:** Every change to `plates/compiler/`, `plates/native/`, `plates/cli/`, or `plates/tools/` must preserve bit-exact `Stage 1 == Stage 2` across all 5 tool binaries (`./scripts/bootstrap-stage0.sh`) and bit-exact `.wasm` seeds (`terrane bootstrap --check`).
6. **Spec-first workflow (`.trn.v.md` before `.trn`):** Whenever adding or changing observable behavior of a Terrane module, **update its `.trn.v.md` specification first** (contracts, capabilities, budgets, examples/scenarios) before editing `.trn`. Rely on Terrane's mechanical verification oracle (`.trn.v.md` contracts + Z3 proofs + runtime export guards + deterministic scenarios/fuzz) rather than LLM review loops. If `.trn.v.md` cannot yet express a behavioral contract, explicitly flag that spec-language gap to the user.
7. **Post-feature dogfooding retrospective:** After implementing any significant feature, `std` plate, or compiler/CLI capability, briefly note any rough edges, IR/spec ergonomics friction, or follow-up improvement opportunities encountered while building and dogfooding it so they can be fed back into the roadmap.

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
