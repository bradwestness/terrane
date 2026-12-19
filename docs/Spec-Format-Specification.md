# Terrane VerifiedMark Conformance & Runtime Bindings

**Implements:**
- [VerifiedMark Core `v0.2`](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md)
- [VerifiedMark WebAssembly Profile (`verifiedmark-wasm/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)

The canonical `*.trn.v.md` specification grammar, WebAssembly resource ceilings (`## Limits`: `Profile`, `Wasm size`, `Memory`, `Fuel`, `Overflow: bv`), `buf` / cross-plate `ns::Type` types, Merkle-pinned & capability-attenuated `## Dependencies`, `## Includes`, `## Entrypoint`, `## Routes`, and `.wit` mapping are defined in the tool-agnostic **[VerifiedMark WebAssembly Profile](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)**.

This page documents **Terrane's tool-specific implementation bindings** (file layout, self-hosted compiler passes, nested-compiler capabilities, CLI/MCP drivers, and Cranelift AOT). For a tutorial walkthrough, see [[Human Spec Format (.trn.v.md)|Spec-Format]].

---

## 1. File Layout & PR Diff Hygiene

| Artifact | Terrane Convention |
| :--- | :--- |
| **Module Spec** | `<plate>/<name>.trn.v.md` |
| **Plate Manifest** | `<plate>/_plate.trn.v.md` (monotonic `## Permissions`, `## Limits`, `## Includes`) |
| **Implementation IR** | `<plate>/.trn/<name>.trn` (canonical SSA/ANF S-expression IR) |
| **Native Test Suites** | `<plate>/tests/*.trn.v.md` paired with `<plate>/tests/.trn/*.trn` (excluded from production builds, exports, and Merkle roots) |
| **Bootstrap Seeds** | `plates/compiler/.trn/bootstrap/*.wasm` and `plates/cli/.trn/bootstrap/cli.wasm` |
| **PR Diff Hygiene** | `**/.trn/**/*.trn linguist-generated=true` and `**/.trn/**/*.wasm linguist-generated=true` in `.gitattributes` |

---

## 2. Terrane Self-Hosting Capabilities

In addition to all standard VerifiedMark Core capabilities, Terrane registers two host-confined capabilities used strictly by self-hosted compiler and CLI driver Plates (`plates/cli/`):

| Capability | Semantics |
| :--- | :--- |
| `smt` | Confined invocation of the host Z3 SMT solver bridge inside `cli/verify/driver`. |
| `wasm` | Confined nested execution of self-hosted WebAssembly compiler passes inside `cli/bootstrap/driver` and `cli/verify/driver`. |

During WebAssembly emission (`wasm_emit.wasm`), Terrane statically strips every host import outside the module's effective `## Permissions` set so forbidden host calls cannot even be linked.

---

## 3. Self-Hosted Verification Pipeline & Tooling

All 12 compiler, optimizer, spec, linking, verification, value-oracle, and docgen passes are themselves VerifiedMark-specified Terranes compiled to bit-exact `Stage 2 == Stage 3` WebAssembly seeds:

- **Verification (`terrane verify` / `terrane mcp`):** Runs `spec_parser.wasm` -> `plate_linker.wasm` -> `ir_checker.wasm` -> `spec_verify.wasm` (anti-cheat contract & `## Invariants` overlay) -> `smt_vcgen.wasm` + Z3 -> `ir_opt.wasm` (constant folding, strength reduction, leaf inlining, struct SRA) -> `wasm_emit.wasm` (hoisted base pointers, folded memargs, runtime export precondition guards) -> `spec_values.wasm` + Wasmtime deterministic execution. Passing `--json` emits canonical [`verifiedmark-report/0.2`](https://github.com/bradwestness/verifiedmark/blob/main/schemas/verify-report.v0.2.schema.json) diagnostics and counterexample witnesses (`profile: "verifiedmark-wasm/0.2"`).
- **Native Test Runner (`terrane test`):** Discovers `<plate>/tests/*.trn.v.md`, executes zero-argument `## Tests` exports, and verifies `## Expect Failure` negative proofs/capability rejections.
- **HTTP Serving (`terrane serve`):** Serves `## Routes` over a zero-extra-dependency HTTP/1.1 bridge with per-request Wasmtime sandboxing, `headers: bytes` / `body: bytes` / `query: bytes` binding, and transactional `SimDb` persistence.
- **Exports & Native AOT:** `terrane wit` (documented `.wit`), `terrane openapi` (OpenAPI 3.1.0 + JSON Schema 2020-12 from `## Routes`, contracts, and scenarios via `doc_emit.wasm`), `terrane doc` (static HTML API reference via `doc_emit.wasm`), and `terrane emit --aot` / `terrane build --aot --release` (Cranelift `.cwasm` AOT).
- **Deterministic Simulation Hosts:** Virtualized `SimFs`, `SimHttp`, `SimDb`, `SimNet`, `SimChan`, virtual clock, and seeded PRNG backing `#### Simulate` with zero bytecode rewriting.

---

## 4. Portable `spec_parser.wasm` Linter & Cross-Implementation Conformance

`plates/compiler/.trn/bootstrap/spec_parser.wasm` is a standalone, **zero-import** (~27 KB) pure WebAssembly module implementing both VerifiedMark Core `v0.2` and the WebAssembly Profile (`verifiedmark-wasm/0.2`). Any WebAssembly host can instantiate it with an empty import object and call `lint_spec_md(src, core_only)` or `lint_spec_status(src, core_only)`.

From the Terrane CLI:

```bash
# Lint Terrane specs against the WebAssembly Profile (default)
terrane lint plates --profile wasm

# Lint portable specs strictly against VerifiedMark Core v0.2 (rejecting Wasm-only extensions)
terrane lint path/to/specs --profile core --json
```

Terrane CI checks out the canonical [VerifiedMark](https://verifiedmark.westness.cc/) ([`bradwestness/verifiedmark`](https://github.com/bradwestness/verifiedmark)) conformance corpus (`conformance/valid/`, `conformance/invalid/`, `conformance/profiles/wasm/`, and shared execution verdicts) on every commit and pull request, running `crates/terrane/tests/verifiedmark_conformance.rs`, `terrane lint`, and `check-shared-execution.py` (default and `--wide`). Pre-built CLI binaries and the standalone `terrane-verifiedmark-linter-*.wasm` module are published on [GitHub Releases](https://github.com/bradwestness/terrane/releases).

### Canonical VerifiedMark Verifiers

| Verifier | Profile | Spec Suffix |
| :--- | :--- | :--- |
| **[Terrane](https://github.com/bradwestness/terrane)** | [WebAssembly (`verifiedmark-wasm/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md) | `*.wasm.v.md` / `*.trn.v.md` |
| **[Floorplan](https://github.com/bradwestness/Floorplan)** | [.NET / C# (`verifiedmark-dotnet/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/dotnet.md) | `*.cs.v.md` |
| **[Plimsoll](https://github.com/bradwestness/plimsoll)** | [Rust (`verifiedmark-rust/0.2`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/rust.md) | `*.rs.v.md` |
| **[Antivenin](https://github.com/bradwestness/antivenin)** | [Python (`verifiedmark-python/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/python.md) | `*.py.v.md` |
| **[Storeypole](https://github.com/bradwestness/storeypole)** | [Go (`verifiedmark-go/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/go.md) | `*.go.v.md` |
| **[Portafilter](https://github.com/bradwestness/portafilter)** | [TypeScript (`verifiedmark-ts/0.1`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/typescript.md) | `*.ts.v.md` / `*.js.v.md` |
