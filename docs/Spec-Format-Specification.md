# Terrane VerifiedMark Conformance & Runtime Bindings

**Implements (Frozen for Terrane `1.x`):**
- [VerifiedMark Core (`verifiedmark-core/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md)
- [VerifiedMark WebAssembly Profile (`verifiedmark-wasm/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)
- **Terrane `1.x` Declarative Binding** (10 additive Plate/app sections + source complexity `## Limits`, ratcheted for `1.x` compatibility via `scripts/check-api-compat.py` against `.terrane/api-compat-1.0-baseline.json`)

The canonical `*.trn.v.md` specification grammar, WebAssembly resource ceilings (`## Limits`: `Profile`, `Wasm size`, `Memory`, `Fuel`, `Overflow: bv`), `buf` / cross-plate `ns::Type` types, Merkle-pinned & capability-attenuated `## Dependencies`, `## Includes`, `## Entrypoint`, `## Routes`, and `.wit` mapping are defined in the tool-agnostic **[VerifiedMark WebAssembly Profile](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)** (pinned at `v0.5.0` in Terrane CI). When upstream VerifiedMark publishes `1.0`, Terrane `1.x` will accept both `0.5` and `1.0` additively without breaking existing specs.

This page documents **Terrane's frozen `1.0` tool-specific bindings** (file layout, declarative Plate sections, self-hosted compiler passes, nested-compiler capabilities, CLI/MCP drivers, and direct native AOT). For a tutorial walkthrough, see [[Human Spec Format (.trn.v.md)|Spec-Format]].

---

## 1. Frozen `1.0` Terrane Declarative Sections & Limits

In addition to every `verifiedmark-core/0.5` and `verifiedmark-wasm/0.5` section (`## Permissions`, `## Dependencies`, `## Constants`, `## Limits`, `## Includes`, `## Invariants`, `## Entrypoint`, `## Behavior`, `## Tests`, `## Interface`, `## Bindings`, `## Implements`, `## Imports`, `## State Machine`, `## Expect Failure`, `## Routes`, `## Topology`, `## Sequence`), Terrane `1.x` provides **10 declarative application/tooling sections** (strictly rejected in `--profile core`, accepted in default `--profile wasm` except `## Guidance` which is allowed in both):

| Section | Scope | Purpose |
| :--- | :--- | :--- |
| `## Assets` | `wasm` | Static asset manifest (`embed`, `disk`, `external`) with BLAKE3 fingerprinting for Pave & web servers |
| `## Wasm` | `wasm` | BLAKE3-pinned polyglot Core Wasm 1.0 library imports (inferred `Only: alloc` when zero-import) |
| `## Config` | `wasm` | Typed 12-factor configuration table (`int`, `string`, `bool`, `secret`, defaults, ranges) |
| `## Models` | `wasm` | Declarative typed models (`### \`ModelName\`` + `- \`field: type\` (facets...)`) compiling to a verified `Only: alloc` `<plate>/models` module with structs, SoA `<Model>List`, `default_*`, `validate_*`, `bind_*_{form,query,json}`, and `encode_*_json_into` |
| `## Services` | `wasm` | Singleton and request-scoped service declarations (`ext/host`) |
| `## Grpc` | `wasm` | Compile-time `.proto` schema bindings and gRPC service dispatch codegen |
| `## GraphQL` | `wasm` | Top-level `schema.graphql` SDL + `QueryPlan` / `ext/graphql` contract codegen (`terrane gen graphql`) |
| `## OData` | `wasm` | Top-level `metadata.csdl.xml` CSDL + `QueryPlan` / `ext/odata` contract codegen (`terrane gen odata`) |
| `## App` | `wasm` | Cross-platform Desktop & Mobile application manifest (`Id`, `Name`, `Mode`, `Theme`, `Icon`, `Device:`, `AndroidShell`, `IosShell`) |
| `## Guidance` | `core`, `wasm` | Structured authoring guidance indexed by `terrane_std_catalog` for AI coding agents |

Terrane `1.0` also freezes five source-shape complexity directives inside `## Limits` (`Max fn params` / `Max params`, `Max fn branches` / `Max branches`, `Max loop depth`, `Max fn lines`, `Max file lines`) alongside the canonical `verifiedmark-wasm/0.5` directives (`Profile`, `Overflow`, `Wasm size`, `Memory`, `Fuel`). Every accepted `##` section, capability keyword (`15` total), `## Limits` directive (`12` total), and report/profile ID is mechanically ratcheted on every PR by `scripts/check-api-compat.py`.

---

## 2. File Layout & PR Diff Hygiene

| Artifact | Terrane Convention |
| :--- | :--- |
| **Module Spec** | `<plate>/<name>.trn.v.md` |
| **Plate Manifest** | `<plate>/_plate.trn.v.md` (monotonic `## Permissions`, `## Limits`, `## Includes`) |
| **Implementation IR** | `<plate>/.trn/<name>.trn` (canonical SSA/ANF S-expression IR) |
| **Native Test Suites** | `<plate>/tests/*.trn.v.md` paired with `<plate>/tests/.trn/*.trn` (excluded from production builds, exports, and Merkle roots) |
| **Bootstrap Seeds** | `plates/compiler/.trn/bootstrap/*.wasm` and `plates/cli/.trn/bootstrap/cli.wasm` |
| **PR Diff Hygiene** | `**/.trn/**/*.trn linguist-generated=true` and `**/.trn/**/*.wasm linguist-generated=true` in `.gitattributes` |

---

## 3. Terrane Self-Hosting Capabilities

In addition to all standard VerifiedMark Core capabilities, Terrane registers two host-confined capabilities used strictly by self-hosted compiler and CLI driver Plates (`plates/cli/`):

| Capability | Semantics |
| :--- | :--- |
| `smt` | Confined invocation of the host Z3 SMT solver bridge inside `cli/verify/driver`. |
| `wasm` | Confined nested execution of self-hosted WebAssembly compiler passes inside `cli/bootstrap/driver` and `cli/verify/driver`. |

During WebAssembly emission (`wasm_emit.wasm`), Terrane statically strips every host import outside the module's effective `## Permissions` set so forbidden host calls cannot even be linked.

---

## 4. Self-Hosted Verification Pipeline & Tooling

All 12 compiler, optimizer, spec, linking, verification, value-oracle, and docgen passes are themselves VerifiedMark-specified Terranes compiled to bit-exact `Stage 2 == Stage 3` WebAssembly seeds:

- **Verification (`terrane verify` / `terrane mcp`):** Runs `spec_parser` -> `plate_linker` -> `ir_checker` -> `spec_verify` (anti-cheat contract, `## Constants`, & `## Invariants` overlay) -> `smt_vcgen` + Z3 (with BLAKE3 proof caching, `exists`/`count`/`permutation` lowering, and recursion termination proofs) -> `ir_opt` (constant folding, strength reduction, leaf inlining, struct SRA) -> `wasm_emit` (hoisted base pointers, folded memargs, runtime export precondition guards) -> `spec_values` + native scenario/fuzz execution -> Stage 10 `vacuity` trivial-stub refutation. Passing `--json` emits canonical [`verifiedmark-report/0.5`](https://github.com/bradwestness/verifiedmark/blob/main/schemas/verify-report.v0.5.schema.json) diagnostics, per-subject `evidence[]`, `summary.stub_checks`, `summary.unchecked_exports`, and counterexample witnesses (`profile: "verifiedmark-wasm/0.5"`).
- **Native Test Runner (`terrane test`):** Discovers `<plate>/tests/*.trn.v.md`, executes zero-argument `## Tests` exports, and verifies `## Expect Failure` negative proofs/capability rejections.
- **HTTP Serving (`terrane serve`):** Serves `## Routes` over a zero-external-dependency HTTP/1.1 server (`terrane-net`) with `headers: bytes` / `body: bytes` / `query: bytes` binding and transactional storage.
- **Exports & Native AOT:** `terrane wit` (documented `.wit`), `terrane openapi` (OpenAPI 3.1.0 + JSON Schema 2020-12 from `## Routes`, contracts, and scenarios via `doc_emit`), `terrane doc` (static HTML API reference via `doc_emit`), and `terrane emit --native` / `terrane build --native` (direct ELF64 / Mach-O / PE64 bare-metal executables).
- **Deterministic Simulation Hosts:** Virtualized `SimFs`, `SimHttp`, `SimDb`, `SimNet`, `SimChan`, virtual clock, and seeded PRNG backing `#### Simulate` with zero bytecode rewriting.

---

## 5. Portable `spec_parser.wasm` Linter & Cross-Implementation Conformance

`plates/compiler/.trn/bootstrap/spec_parser.wasm` is a standalone, **zero-import** (~35 KB) pure WebAssembly module implementing both VerifiedMark Core (`verifiedmark-core/0.5`) and the WebAssembly Profile (`verifiedmark-wasm/0.5`). Any WebAssembly host can instantiate it with an empty import object and call `lint_spec_md(src, core_only)` or `lint_spec_status(src, core_only)`.

From the Terrane CLI:

```bash
# Lint Terrane specs against the WebAssembly Profile (default)
terrane lint plates --profile wasm

# Lint portable specs strictly against VerifiedMark Core 0.5 (rejecting Wasm-only extensions)
terrane lint path/to/specs --profile core --json
```

Terrane CI checks out the canonical [VerifiedMark](https://verifiedmark.westness.cc/) ([`bradwestness/verifiedmark`](https://github.com/bradwestness/verifiedmark)) conformance corpus (`conformance/valid/`, `conformance/invalid/`, `conformance/profiles/wasm/`, `conformance/profile-invalid/wasm/`, and shared execution verdicts) on every commit and pull request, running `terrane lint` and `check-shared-execution.py` (default, `--wide`, `--probe-03`, `--probe-04`, `--probe-05`, and `--probe-fuzz`) directly on the self-hosted native `terrane` toolchain. Pre-built CLI binaries and the standalone `terrane-verifiedmark-linter-*.wasm` module are published on [GitHub Releases](https://github.com/bradwestness/terrane/releases).
