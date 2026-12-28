# Terranes & Plates Architecture

Terrane avoids traditional package-manager failure modes (`node_modules` bloat, mutable semver diamond conflicts, arbitrary `build.rs` supply-chain execution, and capability laundering) by combining **Plates** (capability-bounded package & meta-package bundles), its **BLAKE3 content-addressed graph**, **`.trn.v.md` capability contracts**, and the **WebAssembly Component Model**.

> Just like geological **terranes** accrete into tectonic **plates** along explicit fault boundaries, a Terrane **terrane** (module) is a single verified crustal unit, and a **plate** is a capability-bounded, BLAKE3-Merkle-pinned bundle of terranes—or recursively a **meta-plate** bundling sub-plates—that composes along typed `.trn.v.md` / `.wit` interfaces.

### Glossary

| Term | File / CLI | Meaning |
| :--- | :--- | :--- |
| **Terrane** *(module)* | `foo.trn` + `foo.trn.v.md` | Single verified implementation + human-audited fault-boundary spec |
| **Plate** | `_plate.trn.v.md` / `terrane plate` | Capability-bounded bundle of terranes enforcing directory-wide monotonic capability & resource ceilings; recursively composes sub-plates via `## Includes` (a **meta-plate**) |
| **Dependency** | `## Dependencies` | Capability-attenuated plate import with optional `blake3:` Merkle pin |

---

## 1. Standalone Plates Layout: `plates/` + Local `.trn/`, Hierarchical Namespaces & Directory Policies

Inside a Terrane workspace, each **Plate** is a completely self-contained directory under `plates/` (or at the repo root for a single-Plate project): human-authored `_plate.trn.v.md` manifests and `<name>.trn.v.md` boundary specs sit cleanly at the top level, while checked-in, Z3-verified `.trn` implementations live in a local hidden `.trn/` subfolder (`**/.trn/**/*.trn linguist-generated=true` in `.gitattributes` so human PR diffs focus on `.trn.v.md` boundaries):

```text
my-service/
  plates/
    _plate.trn.v.md           # optional workspace-wide ceiling
    billing/
      _plate.trn.v.md         # Plate manifest & monotonic capability/budget ceiling
      ledger.trn.v.md         # human boundary spec
      vat.trn.v.md
      .trn/
        ledger.trn          # checked-in, Z3-verified agent impl
        vat.trn
```

*(A single-Plate repository doesn't even need a `plates/` wrapper: place `_plate.trn.v.md`, `ledger.trn.v.md`, and `.trn/ledger.trn` directly at the repo root and `terrane verify` / `terrane doc` auto-detect it.)*

- **Hierarchical namespaces (`a/b/c`):** Terranes and specs declare slash-separated namespaces (`(module compiler/sexpr_lexer ...)` in S-expr IR, `# compiler/sexpr_lexer` in `.trn.v.md`), and cross-namespace calls use `::` (`(call std/alloc/vec::vec_new ...)`).
- **Direct WIT mapping:** `terrane wit` maps `compiler/sexpr_lexer` cleanly to `package compiler:sexpr-lexer@0.1.0; world sexpr-lexer { ... }` (while single-segment names default to `package terrane:<name>@0.1.0;`).
- **Monotonic directory policies (`_plate.trn.v.md`):** Drop an optional `_plate.trn.v.md` into any `plates/` directory to enforce capability and budget ceilings across the entire subtree:

```markdown
# compiler

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 25,000
```

- **Strict monotonic tightening:** Child policies and leaf specs inherit ancestor ceilings automatically and can only narrow them further—any attempt to widen an allowlist, enable a denied capability, or exceed an ancestor Wasm/memory/fuel ceiling fails verification immediately at the `policy` gate.
- **Recursive convention verification:** Run `terrane verify` (defaults to `plates/`, or `.` for a single-Plate repo), `terrane verify plates/compiler`, or `terrane verify examples/snippets/arena_sum.trn.v.md` — Terrane resolves `<dir>/.trn/<name>.trn` automatically, loads ancestor `_plate.trn.v.md` ceilings, and verifies every module in one pass.
- **Content-addressed identity (`#blake3`):** Beneath the human namespace tree, every function's canonical identity is the BLAKE3 hash of its normalized AST (`#a3d95896`). Circular dependencies are impossible by construction, and multiple versions can safely coexist during incremental agent refactors.

---

## 2. Plates & Meta-Plates (`_plate.trn.v.md`)

Instead of forcing consumers to import dozens of individual `.wasm` files, Terrane groups verified modules into **Plates**—and a plate can recursively bundle sub-plates via `## Includes` (a **meta-plate**):

```markdown
# std

Terrane standard library meta-plate bundling pure zero-allocation primitives (`std/core`),
arena containers (`std/alloc`), and virtualized deterministic host plates
(`std/io`, `std/time`, `std/rand`).

## Permissions
- Only: `alloc`, `io`, `clock`, `rng`

## Includes
- `std/core`
- `std/alloc`
- `std/io`
- `std/time`
- `std/rand`
```

Every resolved plate has a deterministic **BLAKE3 Merkle root** computed over the sorted `(namespace, spec_hash, module_hash)` of every transitively included module:

```bash
# Inspect a plate or meta-plate (sub-plates, members, capability ceiling, BLAKE3 Merkle root)
terrane plate inspect std

# Verify every module and policy ceiling inside a plate
terrane plate verify std
```

### Executable Plates (`main.trn.v.md` & `## Entrypoint`)

Any standalone Plate becomes directly runnable and buildable with zero extra configuration when it either:
1. Contains a root `main.trn.v.md` exporting `main` (convention, e.g., `examples/greeter/main.trn.v.md`), or
2. Declares an explicit `## Entrypoint` in `_plate.trn.v.md` (`- \`app/cli::run\`` or `- \`runner\`` defaulting to `::main`).

`_plate.trn.v.md` `## Permissions` and `## Limits` directly define the capability sandbox—disallowed host imports are statically rejected and never linked into the target binary:

```bash
# Run the sole executable Plate (or single-Plate root repo), forwarding CLI args
terrane run
terrane run -- Alice
terrane run greeter -- World

# Build to native executable, WebAssembly module, or Component
terrane build examples/greeter --native -o /tmp/greeter
terrane build examples/greeter --component -o /tmp/greeter.component.wasm
terrane build greeter --verify
terrane build greeter --aot
```

### Importing Polyglot WebAssembly Libraries (`## Wasm`)

Any Plate can import third-party or polyglot `.wasm` libraries (compiled from Rust, C, Zig, Go, or any other language targeting Core Wasm 1.0 or WASI Preview 1) directly in `_plate.trn.v.md` with optional `blake3:` content pinning:

```markdown
## Wasm
- `text_kit` <- `wasm/text_kit.wasm` (blake3: `9f35a7b7...`)
- `wasi_kv` <- `wasm/wasi_kv.wasm` (blake3: `eb6bb851...`)
```

At compile time, Terrane verifies each `blake3:` digest (failing closed on mismatch), inspects imports to compute minimal capabilities (`Only: alloc` for pure zero-import `.wasm`, `Only: alloc, io, fs` for WASI/env imports — enforced against the Plate's `## Permissions` ceiling), and lifts the `.wasm` binary ahead-of-time via `runtime/wasm_aot/lift::lift_wasm_library` into a typed virtual Terrane module `<plate>/wasm/<alias>` (exposing `AotRt`, `open(fs_root, fs_ro)`, `mem_write`, `mem_read`, `mem_write_cstr`, `mem_read_cstr`, `mem_load32`, `mem_store32`, `trap_code`, `exit_code`, plus one typed wrapper per exported Wasm function). Imported `.wasm` libraries compile directly into single-file native executables across all 4 targets with zero runtime interpreter or shared-library dependencies, and `.terrane/cache/trno/` caches the lifted module automatically. See [`examples/polyglot/`](../examples/polyglot/README.md).

### Importing Plates with Capability Attenuation (`## Dependencies`)

A consumer imports an entire plate or meta-plate in one line, optionally pinning its BLAKE3 Merkle root and clamping the capabilities it is willing to delegate (`allow: ...`):

```markdown
## Permissions
- Only: `alloc`

## Dependencies
- `std` (`blake3:361281f7c68f`, allow: `alloc`)
```

- **Static Capability Attenuation:** Even though the `std` meta-plate includes both `std/core` (`Only: pure`) and `std/alloc` (`Only: alloc`), importing `- \`std\` (allow: pure)` lets a module call pure `std/core/hash::mix53` or `std/core/utf8::is_valid_utf8` while **statically rejecting** any call into `std/alloc` at verification time (`dependencies` gate).
- **Spec-Driven Visibility:** Cross-Plate calls (`ns::fn`) may only target functions declared under `## Behavior` in the dependency's `<ns>.trn.v.md` spec; internal helpers (e.g., `std/alloc/map::hash_key`, `std/alloc/map::map_rehash`, `std/alloc/heap::entry_less`) remain private to their module and are omitted from spec-compiled `.wasm` export tables.
- **Automatic Call-Graph Tree-Shaking:** `terrane::spec::linker` performs a deterministic BFS from the consumer's functions and links **only** the transitively reachable dependency functions & structs (for example, `examples/snippets/.trn/std_demo.trn` imports all of `std` yet strips unused functions to emit a tiny `.wasm` binary).
- **Modular Z3 Verification:** Consumer functions are proved against imported modules' audited `.trn.v.md` `requires`/`ensures` contracts without re-proving the plate's internal implementations.
- **BLAKE3 Merkle Pinning:** Any drift or tampering inside any module of a pinned plate changes its Merkle root and immediately fails verification.

### Standard Library Meta-Plate (`std`)

Terrane ships its verified `std` meta-plate at `plates/std/` (**855/855 Z3 proofs** across 20 terranes in 11 standalone sub-plates) stratified into `std/core`, `std/alloc`, and Tier-2 virtualized host/DST plates (`std/io`, `std/time`, `std/rand`, `std/async`, `std/fs`, `std/http`, `std/db`, `std/net`, `std/sim`). See [[Standard Library & Async|Standard-Library-and-Async]] for the full capability-stratified catalog.

---

## 3. Distribution & Polyglot Interop

Because `.trn.v.md` exports standard **WebAssembly Interface Types (`.wit`)** and WebAssembly Component Model binaries (`--component`), Terrane distributes Plates directly over standard **OCI Distribution Spec v1.1** registries (`ghcr.io`, Docker Hub, `wkg`, private registries) with zero bespoke centralized registry:

```bash
# Push a verified Plate (plus optional WebAssembly Component layer) to an OCI registry
terrane plate push greeter ghcr.io/org/terrane-greeter:0.1.0 --component

# Pull a BLAKE3-pinned Plate into the local OCI cache (~/.cache/terrane/oci/plates)
terrane plate pull ghcr.io/org/terrane-greeter:0.1.0 --hash blake3:<64-hex>
```

- **OCI Artifact Layers:** Every pushed Plate uses `application/vnd.oci.image.manifest.v1+json` with a deterministic USTAR source/spec tarball (`application/vnd.terrane.plate.v1+tar`) and optional pre-verified WebAssembly Component (`application/vnd.wasm.component.v1+wasm`).
- **Dual Integrity Verification:** `terrane plate pull` verifies every layer's `sha256:` digest, rejects path traversal / symlinks in archives, and recomputes the canonical `terrane-plate-v1` BLAKE3 Merkle root via `inspect_plate` against both `org.terrane.plate.blake3` and `--hash` before installing.
- **Automatic Cache Resolution:** Pulled Plates installed under `TERRANE_OCI_CACHE/plates` (default `~/.cache/terrane/oci/plates`) are searched automatically by `terrane verify`, `terrane build`, and `terrane test` when referenced in `## Dependencies` with a BLAKE3 pin.
- **Authentication:** Anonymous pulls work automatically via `WWW-Authenticate: Bearer` token exchange; set `TERRANE_OCI_TOKEN` (or `GITHUB_TOKEN`) for pushes and private repositories.
- **Polyglot Interop:** Use `terrane build --component`, `terrane emit --component`, and `terrane plate compose` to compose Terrane Components with isolated linear memories or polyglot WIT Components.

---

## 4. Out-of-Band `ext/*` & `ffi/*` Releases, Updates & Security Advisories

While `plates/std/` ships tightly coupled with the `terrane` toolchain, first-party **`plates/ext/*`** and **`plates/ffi/*`** Plates are published independently from the same monorepo whenever a Plate's canonical BLAKE3 Merkle root changes (`.github/workflows/publish-plates.yml` -> `ghcr.io/bradwestness/terrane/<kind>-<name>` under immutable `:blake3-<12hex>`, sortable `:v1-YYYYMMDD-<shortsha>`, and moving compatibility track `:v1` tags).

- **Precedence:** `.terrane/vendor/plates/` (pinned in `terrane.lock`) overrides the bundled toolchain snapshot automatically, so applications can pull an out-of-band bugfix or security patch for `ext/tls` or `ext/postgres` without upgrading the `terrane` compiler.
- **Discovery (`terrane outdated`):** Resolves each Plate's local BLAKE3 Merkle root and compares it against the compatibility track head (`https://terrane.westness.cc/plates/index.json` or live OCI manifest annotations) and security advisories, reporting `up-to-date`, `update-available`, `local-ahead`, or `security` plus whether `## Permissions` stayed identical or widened.
- **Capability-Safe Patching (`terrane update [plate]`):** Downloads the latest compatible digest into `.terrane/vendor/plates/`, verifies its BLAKE3 Merkle root locally, **refuses silent capability widening** unless `--allow-cap-change` is passed, and updates `terrane.lock`.
- **BLAKE3-Indexed Security Audits (`terrane audit`):** Checks the canonical BLAKE3 Merkle root of every resolved Plate (vendored *and* bundled toolchain `std/*`/`ext/*`/`ffi/*` copies) against the OSV-compatible advisory index (`advisories/` -> `https://terrane.westness.cc/advisories/index.json`, or `--db <path> --offline` in air-gapped CI), exiting non-zero on unpatched advisories.

See [[Agentic Confidence|Agentic-Confidence]] for how Terrane's own 12-pass self-hosted compiler is structured as the `plates/compiler/` Plate under `Only: alloc`.
