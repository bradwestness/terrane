# Modules & Packages Architecture

Terrane avoids traditional package-manager failure modes (`node_modules` bloat, mutable semver diamond conflicts, arbitrary `build.rs` supply-chain execution, and fragile file-path refactors) by combining its **BLAKE3 content-addressed graph**, **`.trnspec` capability contracts**, and the **WebAssembly Component Model**.

> Just like geological *terranes* accrete onto a continent along explicit fault boundaries, Terrane packages are isolated, capability-capped Wasm Components that compose along typed `.trnspec` / `.wit` interfaces.

---

## 1. Intra-Project Modules: Hierarchical Namespaces, Directory Policies & Content-Addressed DAG

Inside a project, humans organize specs and implementations by **convention-over-configuration directory trees**, while the compiler identifies every function by its **BLAKE3 content hash**:

- **Hierarchical namespaces (`a/b/c`):** Modules and specs declare slash-separated namespaces (`(module compiler/sexpr_lexer ...)`, `# compiler/sexpr_lexer`, `spec compiler/sexpr_lexer v1 { ... }`), and cross-namespace calls use `::` (`(call compiler/sexpr_lexer::pack_meta ...)`).
- **Direct WIT mapping:** `terrane wit` maps `compiler/sexpr_lexer` cleanly to `package compiler:sexpr-lexer@0.1.0; world sexpr-lexer { ... }` (while single-segment names default to `package terrane:<name>@0.1.0;`).
- **Monotonic directory policies (`_policy.trnspec.md` / `_policy.trnspec`):** Drop an optional `_policy.trnspec.md` into any spec directory to enforce capability and budget ceilings across the entire subtree:

```markdown
# compiler

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 128 KB
- Fuel: <= 10,000
```

- **Strict monotonic tightening:** Child policies and leaf specs inherit ancestor ceilings automatically and can only narrow them further—any attempt to widen an allowlist, enable a denied capability, or exceed an ancestor Wasm/memory/fuel ceiling fails verification immediately at the `policy` gate.
- **Recursive convention verification:** Run `terrane verify specs/compiler compiler` to walk the spec tree, load ancestor `_policy.trnspec.md` ceilings, match each spec by exact module namespace or relative path stem, and verify every module in one pass.
- **Content-addressed identity (`#blake3`):** Beneath the human namespace tree, every function's canonical identity is the BLAKE3 hash of its normalized AST (`#a3d95896`). Circular dependencies are impossible by construction, and multiple versions can safely coexist during incremental agent refactors.

---

## 2. Cross-Package Dependencies: Proof-Carrying Wasm Components

A published Terrane package is a **content-addressed, pre-verified artifact** rather than a tarball of raw source code with build scripts:

1. **Boundary Spec (`.trnspec` + `.wit`):** Exported types, capability requirements, and `requires`/`ensures` contracts used directly by callers' Z3 proofs.
2. **Compiled Component (`.wasm`):** Validated, zero-GC WebAssembly Component binary.
3. **Content Hash (`#blake3`):** Cryptographic pin covering both the boundary spec and compiled component.

Dependencies are declared with explicit **capability attenuation** (non-YAML syntax inside `.trnspec` or a workspace manifest):

```rust
deps {
  // Pure crypto — physically cannot touch io, clock, rng, or network
  blake3: "ghcr.io/terrane/blake3#9f2c8a11"  allow: []

  // Local parser component — bump-allocated linear memory only, zero host I/O
  sexpr:  "./pkgs/sexpr#4b11e02d"            allow: [alloc]
}
```

### Architectural Properties

- **Least-Privilege Supply-Chain Security:** A dependency (and everything inside it) literally cannot access the filesystem, network, clock, or RNG unless the consumer explicitly delegates that capability in `allow: [...]`.
- **Zero-Context Consumption for Agents:** An AI coding agent calling `sexpr` never needs to read `sexpr`'s implementation body—only its compact `.trnspec` contract summary, which Z3 enforces automatically at every call site.
- **No Diamond Dependency Hell:** Wasm Components maintain isolated linear memories and communicate strictly across typed WIT interfaces. If package `A` depends on `util#1111` and package `B` depends on `util#2222`, both compose side by side with zero symbol collisions.
- **Single-Binary Composition:** Standard WebAssembly composition (`wac` / `wasm-compose`) links all component dependencies into one self-contained `.wasm` binary, which Cranelift AOT compiles into a single native artifact.

---

## 3. Distribution & Polyglot Interop

Because `.trnspec` exports standard **WebAssembly Interface Types (`.wit`)**, Terrane does not require a bespoke centralized package registry:

- **Standard OCI Registries:** Wasm Components distribute natively over existing OCI registries (`ghcr.io`, Docker Hub, private registries) using Bytecode Alliance tooling (`wkg`).
- **Polyglot Interop:** A Terrane module can import a Rust-compiled Wasm Component (e.g., `blake3.wasm` or `z3-bridge.wasm`) through the exact same `deps` boundary—and Rust, Go, Python, or JS hosts can import compiled Terrane packages directly.

---

## 4. Alignment with Self-Hosting

The package model is also Terrane's incremental self-hosting blueprint—each compiler pass is developed as an isolated package with a minimal capability grant:

| Component Package | Allowed Capabilities | Boundary |
| :--- | :--- | :--- |
| `terrane-parse` | `[alloc]` | Source bytes → canonical AST |
| `terrane-check` | `[alloc]` | AST → diagnostics & typed holes |
| `terrane-smt` | `[alloc, z3]` | AST → SMT proof verdicts & counterexamples |
| `terrane-emit` | `[alloc]` | Verified AST → `.wasm` binary bytes |

---

## Staged Implementation Plan

1. **Local Multi-Module `deps { ... }`:** Support local path + BLAKE3-pinned dependencies between `.trn` modules with strict capability attenuation and cross-module Z3 `requires`/`ensures` checking.
2. **Component Composition:** Link pre-compiled `.wasm` components + `.trnspec` boundaries via WIT / `wasm-compose`.
3. **OCI Registry Fetch & Lockfile:** Pull hash-pinned Wasm Components from OCI registries (`ghcr.io`) with deterministic local caching.
