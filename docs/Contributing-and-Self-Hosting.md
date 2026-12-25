# Contributing & Self-Hosting Compiler Guide

This guide is for contributors working on the **Terrane compiler, native backends, runtime, standard library (`plates/std/`), extensions (`plates/ext/`), or CLI/MCP tools**. If you are building applications *with* Terrane, start with [[Getting Started|Getting-Started]] instead.

---

## 1. Repository Layout

Terrane is **100% self-hosted in verified Terrane Plates** (enforced by `scripts/check-file-sizes.sh` — no Rust, Go, or C host compiler sources live in the repository):

| Directory | Role |
| :--- | :--- |
| `plates/std/` | Standard library meta-plate (**65** terranes across **18** sub-plates, `<= 32 KB` Wasm ceiling) |
| `plates/ext/` | First-party Z3-verified extensions (**12** sub-plates: `pave`, `http`, `sqlite`, `storage`, `config`, `host`, `log`, `otel`, `resilience`, `cli`, `brotli`, `bench`) |
| `plates/compiler/` | **12 / 12** self-hosted compiler & optimizer passes (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`, `orchestrator`, `doc_emit`, `spec_values`, `spec_verify`, `ir_opt`) + `475 KB` bit-exact `.wasm` fallback seeds in `plates/compiler/.trn/bootstrap/` |
| `plates/native/` | Target-isolated native codegen backends: Linux x86-64 ELF64, Linux ARM64 ELF64, macOS ARM64 Mach-O, Windows x86-64 PE64 |
| `plates/runtime/` | Pure-Terrane Wasm 1.0 / WASI Preview 1 / Component interpreter + Streaming Near-Native Wasm-to-Native AOT engine |
| `plates/cli/` | Reusable CLI/MCP library Plates + `plates/cli/.trn/bootstrap/cli.wasm` seed |
| `plates/tools/` | Five capability-scoped native binaries: `terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp` |
| `examples/` | End-to-end applications (`greeter`, `notes`, `weather`, `skypulse`, `peercall`, `host_telemetry`, `polyglot`, `snippets`) |
| `benchmarks/` | Web & systems benchmark suites (`web_frameworks`, `httparena`, `tfb_bench`) |
| `scripts/` | Stage-0 bootstrap (`bootstrap-stage0.sh` / `.ps1` + `stage0-toolchain.lock`), cross-platform CLI/MCP E2E test suite (`test-native-cli.py`), hygiene gate (`check-file-sizes.sh`), Plate-DAG CI planner (`affected-plates.py`), and playground builder (`build-site.sh`) |

Human-authored `.trn.v.md` specs and `_plate.trn.v.md` manifests sit at each Plate's top level; agent-authored `.trn` implementations live in `<plate>/.trn/` and are marked `linguist-generated=true` in `.gitattributes`.

---

## 2. Bootstrapping from Source (`Stage 0 -> Stage 1 == Stage 2`)

Building Terrane from source requires only [`z3`](https://github.com/Z3Prover/z3) on `PATH` (for `prove`/`verify`) and `python3` (for the E2E suite):

```bash
git clone https://github.com/bradwestness/terrane.git
cd terrane

# Downloads & SHA-256-verifies pinned Stage 0 (vN-1 from scripts/stage0-toolchain.lock),
# builds Stage 1 -> Stage 2 (--no-cache), and asserts all 5 binaries match bit-for-bit:
./scripts/bootstrap-stage0.sh
export PATH="$PWD/.terrane/bootstrap/bin:$PATH"
```

On Windows PowerShell:

```powershell
.\scripts\bootstrap-stage0.ps1
$env:PATH = "$PWD\.terrane\bootstrap\bin;$env:PATH"
```

---

## 3. Spec-First Workflow & Layering Rules

1. **Always update `.trn.v.md` before `.trn`:** Every behavioral change starts in the human boundary spec (permissions, contracts, limits, tables, or fuzz properties).
2. **Respect `std/` vs. `ext/` layering:** `std/` and toolchain Plates may never depend on `ext/`; `ext/` depends only on `std/` and sibling `ext/`. Shared pure primitives belong in `std/core`; opinionated wrappers belong in `ext/`. `./scripts/check-file-sizes.sh` enforces layering and flags duplicate exported signatures in CI.
3. **Preserve determinism & fixed-point convergence:** Never introduce wall-clock nondeterminism, unsorted map iteration, or non-reproducible output into compiler passes, caches, or native emitters.

---

## 4. Inspecting Compiler Passes & Refreshing `.wasm` Seeds

You can run individual self-hosted passes directly when debugging compiler changes:

```bash
terrane lex plates/compiler/.trn/sexpr_lexer.trn
terrane parse plates/compiler/.trn/sexpr_parser.trn
terrane check plates/compiler/.trn/ir_checker.trn
terrane prove plates/compiler/.trn/smt_vcgen.trn
terrane emit examples/snippets/.trn/hello_world.trn -o /tmp/hello.wasm
```

Whenever you modify any pass under `plates/compiler/.trn/` or `plates/cli/`, refresh and verify the compact bit-exact `.wasm` fallback seeds (`plates/compiler/.trn/bootstrap/*.wasm` and `plates/cli/.trn/bootstrap/cli.wasm`):

```bash
.terrane/bootstrap/bin/terrane bootstrap
.terrane/bootstrap/bin/terrane bootstrap --check
```

---

## 5. Verification Gates Before Opening a PR

All changes land on `main` via short-lived, semantically named branches (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, `docs/<slug>`) and squash-merged Pull Requests.

Run the full local gate suite before pushing:

```bash
./scripts/check-file-sizes.sh
./scripts/bootstrap-stage0.sh
python3 scripts/test-native-cli.py --bin-dir .terrane/bootstrap/bin
.terrane/bootstrap/bin/terrane lint plates --profile wasm
.terrane/bootstrap/bin/terrane lint examples --profile wasm
.terrane/bootstrap/bin/terrane test plates examples
```

Also update `CHANGELOG.md` under `## [Unreleased]` (and remove shipped items from `ROADMAP.md` so the roadmap stays strictly forward-looking).
