# Terrane Profile for VerifiedMark (`terrane-wasm/0.1`)

**Status:** Working Draft `v0.1` (Normative Profile Specification)  
**Profile ID:** `terrane-wasm/0.1`  
**Core Baseline:** [VerifiedMark Core `v0.1` (Level 2)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md)  
**Extension Rules:** [VerifiedMark Profile & Extension Guide](https://github.com/bradwestness/verifiedmark/blob/main/EXTENSIONS.md)

Terrane implements the full **VerifiedMark Core `v0.1` (Level 2)** specification and extends it with WebAssembly compilation budgets, standalone Plate composition, BLAKE3 Merkle pinning, capability attenuation, HTTP route bindings, and WIT export.

For a tutorial walkthrough of authoring `.trn.md` files, see [[Human Spec Format (.trn.md)|Spec-Format]].

---

## 1. Profile Identity & File Conventions

| Property | Value |
| :--- | :--- |
| **Profile ID** | `terrane-wasm/0.1` |
| **Core Baseline** | `verifiedmark-core/0.1` (Level 2 — full contracts, invariants, fuzz, simulate, Mermaid, test suites) |
| **Module Specification Suffix** | `*.trn.md` |
| **Plate Manifest Filename** | `_plate.trn.md` |
| **Implementation Artifact** | `<plate>/.trn/<name>.trn` (canonical SSA/ANF S-expression IR) |
| **Native Test Suite Location** | `<plate>/tests/*.trn.md` paired with `<plate>/tests/.trn/*.trn` |
| **PR Diff Hygiene** | `**/.trn/**/*.trn linguist-generated=true` and `**/.trn/**/*.wasm linguist-generated=true` in `.gitattributes` |

All non-negotiable VerifiedMark Core invariants apply strictly: GFM renderability, anti-cheat contract overlay, monotonic permission and limit inheritance, reserved `result` parameter prohibition, fail-closed parsing, and deterministic verification verdicts with concrete witnesses.

---

## 2. Core Baseline Summary (`verifiedmark-core/0.1`)

Terrane natively supports every **VerifiedMark Core `v0.1` Level 2** construct defined in [VerifiedMark `SPEC.md`](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md):

- **Header & Docstrings:** `# <module/path>`, prose module/function docstrings, `- Param \`name\`: ...`.
- **`## Permissions`:** `- Only:`, `- Allow:`, `- Deny:` over `none`/`pure`, `alloc`/`memory`, `io`/`i/o`, `console`, `clock`/`time`, `rng`/`random`, `async`, `fs`/`filesystem`, `http`, `db`/`database`, `net`/`network`/`sockets`.
- **`## Constants` & `## Invariants`:** Named spec constants and struct invariants automatically propagated across exports, non-exported internal helpers, and linked downstream consumers.
- **`## Behavior`:** Spec-driven visibility (`### \`fn(...) -> Ret\``), BDD contracts (`Given`, `Returns`, `Then`, `When ..., returns ...`), full expression precedence (`and`, `or`, `not`, `implies`, chained comparisons, `is [not]`, `between ... and ...`, `.field`, `len`, `tag`, `old`, `is`, `load`, `load_u8`, `forall`).
- **`## Limits` (Core):** `- Overflow: checked | unbounded` (`int`).
- **Examples, Fuzzing & Simulation:** Inline GFM pipe tables (`returns`, `seed`, `stdout`), multi-line `#### Case: <label>` with safe relative `@file(...)`, `#### Fuzz`, and `#### Simulate` (with mandatory replay-determinism check).
- **Executable Mermaid Diagrams:** `#### State Machine` (`stateDiagram-v2`), `## Sequence` / `#### Sequence` (`sequenceDiagram`), and `## Topology` (`flowchart`).
- **Native Test Suites:** `## Tests` and `## Expect Failure` (`- Stage:`, `- Contains:`).

The sections below specify every **Terrane-specific extension** added by `terrane-wasm/0.1`.

---

## 3. Host & Cross-Plate Types (Extension Point 2.1)

In addition to VerifiedMark Core portable types (`bool`, `i32`, `int`/`i64`, `float`/`f64`, `bytes`/`text`/`string`/`str`, `unit`, local structs/enums), `terrane-wasm/0.1` adds:

| Terrane Type | Aliases | Semantics |
| :--- | :--- | :--- |
| `buf` | `list`, `buffer` | Indexed linear-memory `i64` buffer with Z3-verified bounds (`len(b)` and `load(b, i)`). |
| `<ns>::<TypeName>` | — | Cross-plate qualified struct or enum type imported from a declared dependency (e.g., `html::HtmlBuilder`, `std/alloc/str_buf::StrBuf`). Downstream modules automatically inherit the dependency's `## Invariants` for `<ns>::<TypeName>`. |

---

## 4. Extended Capabilities & Wasm Sandboxing (Extension Point 2.2)

Terrane adds two host-confined capabilities to `## Permissions` for self-hosted compiler and CLI workloads:

| Capability | Semantics |
| :--- | :--- |
| `smt` | Confined invocation of the host SMT solver bridge (Z3) for self-hosted verification drivers. |
| `wasm` | Confined execution of nested WebAssembly modules (e.g., self-hosted compiler passes inside `cli.wasm`). |

**Static Import Stripping:** During WebAssembly emission (`wasm_emit.wasm`), Terrane strips every host import outside the module's effective `## Permissions` set. Disallowed host functions cannot even be linked into the resulting `.wasm` binary.

---

## 5. Terrane Profile Sections & Directives (Extension Point 2.3)

### 5.1 WebAssembly Resource Ceilings & Bitvector Overflow (`## Limits`)

Extends VerifiedMark Core's `## Limits` section with WebAssembly size, memory, fuel, named profiles, and 64-bit wrapping bitvector arithmetic:

```markdown
## Limits
- Profile: `standard`
- Wasm size: <= 16 KB
- Memory: <= 64 KB
- Fuel: <= 100,000
- Overflow: `checked`
```

| Directive | Aliases | Accepted Values |
| :--- | :--- | :--- |
| `- Profile:` | `Preset` | `embedded` (`strict`), `standard` (`default`), `heavy` (`compiler`) |
| `- Wasm size:` | `Wasm`, `Binary size` | `<= <N> [B \| KB \| KiB \| MB \| MiB]` |
| `- Memory:` | `Arena`, `Arena memory` | `<= <N> [B \| KB \| KiB \| MB \| MiB]` |
| `- Fuel:` | `Instructions` | `<= <N>` (commas/underscores permitted) |
| `- Overflow:` | `SMT mode`, `Arithmetic` | Adds `bv64` (`wrapping` — 64-bit two's-complement bitvectors) alongside Core's `checked` and `unbounded`/`int`. |

**Named Resource Profiles:**

| Profile | Wasm Size | Memory (Arena) | Fuel | Overflow |
| :--- | ---: | ---: | ---: | :--- |
| `embedded` | `4 KB` | `4 KB` | `10,000` | `checked` |
| `standard` | `64 KB` | `1 MB` | `1,000,000` | `checked` |
| `heavy` | `128 KB` | `16 MB` | `50,000,000` | `checked` |

Explicit numeric ceilings override the selected profile for that dimension. All `## Limits` ceilings compose **monotonically** from ancestor `_plate.trn.md` manifests: child manifests and leaf specs may only tighten ceilings, never widen them.

### 5.2 Attenuated & Merkle-Pinned Dependencies (`## Dependencies`)

Declares Plate dependencies with optional **BLAKE3 Merkle root pinning** and **static capability attenuation**:

```markdown
## Dependencies
- `std` (allow: `alloc`)
- `std/html` #a1b2c3d4 (allow: `alloc`)
```

```ebnf
DepBullet = "- " "`" PlatePath "`" [ " #" HexDigest ] [ " (allow: " CapList ")" ] ;
```

- **Attenuation (`allow:`):** Every transitively linked function from that Plate MUST stay within the attenuated capability set, which MUST be a subset of the consumer's effective `## Permissions`.
- **Merkle Pin (`#<hex>`):** Hex prefix (`>= 8` chars or full 64-char BLAKE3 digest) checked against the resolved Plate's deterministic Merkle root.
- **Call-Graph Tree-Shaking:** `plate_linker.wasm` links only transitively reachable functions from declared dependencies and verifies `## Topology` closed-world parity when present.

### 5.3 Meta-Plate Composition (`## Includes`, `_plate.trn.md` Only)

Bundles child sub-plates into a single logical meta-plate namespace (e.g., `plates/std/_plate.trn.md`):

```markdown
## Includes
- `std/core`
- `std/alloc`
- `std/html`
```

Cyclic `## Includes` or `## Dependencies` graphs are rejected at the `dependencies` stage.

### 5.4 Executable Entrypoints (`## Entrypoint`)

Declares the startup function for executable Plates run via `terrane run` or compiled via `terrane build`:

```markdown
## Entrypoint
- `main`
```

### 5.5 Declarative HTTP Routing (`## Routes`)

Declares static HTTP/1.1 routes for Plates served by `terrane serve`:

```markdown
## Routes
- `GET /` -> `handle_index`
- `POST /items/:id` -> `handle_update`
- `GET /static/*` -> `handle_static`
```

- Supported methods: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`.
- Paths MUST start with `/` and contain no spaces; `:param` segments bind path parameters, and handler parameters named `headers`, `body`, `query`, `path`, or `method` (`bytes`) bind the corresponding request fields automatically.
- Every route handler MUST be exported under `## Behavior`, return a validated `std/http/server` response envelope (`bytes`), and have zero normalized route conflicts.

---

## 6. Interop & Artifact Exports (Extension Point 2.5)

1. **WebAssembly Interface Types (`terrane wit`):** Every verified `.trn.md` maps deterministically to a documented `.wit` world (`a/b/c` -> `package a:b-c@0.1.0;`, prose & `- Param` docstrings -> `///` comments, `bytes` -> `list<u8>`, `buf` -> `list<s64>`, `ns::Type` -> kebab-case WIT types).
2. **Static API Documentation (`terrane doc`):** Self-hosted `doc_emit.wasm` generates a searchable HTML reference site from parsed `.trn.md` specs and `_plate.trn.md` ceilings.
3. **Validated WebAssembly & Cranelift AOT (`terrane emit` / `terrane build`):** Emits zero-GC WebAssembly 1.0/2.0 (`.wasm`) with runtime export precondition guards, or native machine code (`.cwasm`) via Cranelift AOT.
