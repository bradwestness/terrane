# Modules & Plates Architecture

Terrane avoids traditional package-manager failure modes (`node_modules` bloat, mutable semver diamond conflicts, arbitrary `build.rs` supply-chain execution, and capability laundering) by combining **Plates** (capability-bounded package & meta-package bundles), its **BLAKE3 content-addressed graph**, **`.trn.md` capability contracts**, and the **WebAssembly Component Model**.

> Just like geological **terranes** accrete into tectonic **plates** along explicit fault boundaries, a Terrane **terrane** (module) is a single verified crustal unit, and a **plate** is a capability-bounded, BLAKE3-Merkle-pinned bundle of terranes—or recursively a **meta-plate** bundling sub-plates—that composes along typed `.trn.md` / `.wit` interfaces.

### Glossary

| Term | File / CLI | Meaning |
| :--- | :--- | :--- |
| **Terrane** *(module)* | `foo.trn` + `foo.trn.md` | Single verified implementation + human-audited fault-boundary spec |
| **Plate** | `_plate.trn.md` / `terrane plate` | Capability-bounded bundle of terranes enforcing directory-wide monotonic capability & resource ceilings; recursively composes sub-plates via `## Includes` (a **meta-plate**) |
| **Dependency** | `## Dependencies` | Capability-attenuated plate import with optional `blake3:` Merkle pin |

---

## 1. Standalone Plates Layout: `plates/` + Local `.trn/`, Hierarchical Namespaces & Directory Policies

Inside a Terrane workspace, each **Plate** is a completely self-contained directory under `plates/` (or at the repo root for a single-Plate project): human-authored `_plate.trn.md` manifests and `<name>.trn.md` boundary specs sit cleanly at the top level, while checked-in, Z3-verified `.trn` implementations live in a local hidden `.trn/` subfolder (`**/.trn/**/*.trn linguist-generated=true` in `.gitattributes` so human PR diffs focus on `.trn.md` boundaries):

```text
my-service/
  plates/
    _plate.trn.md           # optional workspace-wide ceiling
    billing/
      _plate.trn.md         # Plate manifest & monotonic capability/budget ceiling
      ledger.trn.md         # human boundary spec
      vat.trn.md
      .trn/
        ledger.trn          # checked-in, Z3-verified agent impl
        vat.trn
```

*(A single-Plate repository doesn't even need a `plates/` wrapper: place `_plate.trn.md`, `ledger.trn.md`, and `.trn/ledger.trn` directly at the repo root and `terrane verify` / `terrane doc` auto-detect it.)*

- **Hierarchical namespaces (`a/b/c`):** Modules and specs declare slash-separated namespaces (`(module compiler/sexpr_lexer ...)`, `# compiler/sexpr_lexer`), and cross-namespace calls use `::` (`(call std/alloc/vec::vec_new ...)`).
- **Direct WIT mapping:** `terrane wit` maps `compiler/sexpr_lexer` cleanly to `package compiler:sexpr-lexer@0.1.0; world sexpr-lexer { ... }` (while single-segment names default to `package terrane:<name>@0.1.0;`).
- **Monotonic directory policies (`_plate.trn.md`):** Drop an optional `_plate.trn.md` into any `plates/` directory to enforce capability and budget ceilings across the entire subtree:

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
- **Recursive convention verification:** Run `terrane verify` (defaults to `plates/`, or `.` for a single-Plate repo), `terrane verify plates/compiler`, or `terrane verify plates/examples/arena_sum.trn.md` — Terrane resolves `<dir>/.trn/<name>.trn` automatically, loads ancestor `_plate.trn.md` ceilings, and verifies every module in one pass.
- **Content-addressed identity (`#blake3`):** Beneath the human namespace tree, every function's canonical identity is the BLAKE3 hash of its normalized AST (`#a3d95896`). Circular dependencies are impossible by construction, and multiple versions can safely coexist during incremental agent refactors.

---

## 2. Plates & Meta-Plates (`_plate.trn.md`) — Shipped!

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

### Importing Plates with Capability Attenuation (`## Dependencies`)

A consumer imports an entire plate or meta-plate in one line, optionally pinning its BLAKE3 Merkle root and clamping the capabilities it is willing to delegate (`allow: ...`):

```markdown
## Permissions
- Only: `alloc`

## Dependencies
- `std` (`blake3:361281f7c68f`, allow: `alloc`)
```

- **Static Capability Attenuation:** Even though the `std` meta-plate includes both `std/core` (`Only: none`) and `std/alloc` (`Only: alloc`), importing `- \`std\` (allow: none)` lets a module call pure `std/core/hash::mix53` or `std/core/utf8::is_valid_utf8` while **statically rejecting** any call into `std/alloc` at verification time (`dependencies` gate).
- **Spec-Driven Visibility:** Cross-Plate calls (`ns::fn`) may only target functions declared under `## Functions` in the dependency's `<ns>.trn.md` spec; internal helpers (e.g., `std/alloc/map::hash_key`, `std/alloc/map::map_rehash`, `std/alloc/heap::entry_less`) remain private to their module and are omitted from spec-compiled `.wasm` export tables.
- **Automatic Call-Graph Tree-Shaking:** `terrane-spec::linker` performs a deterministic BFS from the consumer's functions and links **only** the transitively reachable dependency functions & structs (for example, `plates/examples/.trn/std_demo.trn` imports all of `std` yet strips unused functions to emit a tiny `.wasm` binary).
- **Modular Z3 Verification:** Consumer functions are proved against imported modules' audited `.trn.md` `requires`/`ensures` contracts without re-proving the plate's internal implementations.
- **BLAKE3 Merkle Pinning:** Any drift or tampering inside any module of a pinned plate changes its Merkle root and immediately fails verification.

### Standard Library Meta-Plate (`std`)

Terrane ships its verified `std` meta-plate at `plates/std/` (**855/855 Z3 proofs** across 20 terranes in 11 standalone sub-plates):

- **`std/core`** (`Only: none` — strictly pure, zero allocation):
  - `std/core/hash` (`rolling53`, `fnv1a64`, `mix53`)
  - `std/core/utf8` (`is_ascii`, `is_valid_utf8`, `count_codepoints`)
  - `std/core/slice` (`bytes_eq`, `starts_with`, `find_byte`)
  - `std/core/fmt` (`i64_decimal_len`, `write_i64`, `write_hex64`)
  - `std/core/parse` (`skip_ws`, `line_end`, `count_lines`, `parse_i64_at`, `parse_hex64_at`)
- **`std/alloc`** (`Only: alloc` — growable structs, tagged enums & Wasm 2.0 `copy_bytes`):
  - `std/alloc/byte_buf` (`ByteBuf`, `with_capacity`, `grow_slice`, `append_bytes`, `concat_three`, `repeat_byte`)
  - `std/alloc/leb128` (`uleb_len`, `encode_uleb`, `encode_sleb`)
  - `std/alloc/vec` (`VecI64`, `vec_new`, `vec_len`, `vec_get`, `vec_set`, `vec_push`, `vec_pop`)
  - `std/alloc/map` (`MapI64`, `map_new`, `map_insert`, `map_get_or`, `map_remove`, power-of-two rehashing & tombstones)
  - `std/alloc/heap` (`MinHeapI64`, FIFO-tie-breaking deterministic min-heap)
  - `std/alloc/result` (`OptionI64`, `ResultI64`, `some`/`none`, `ok`/`err`, `option_unwrap_or`, `result_unwrap_or`, `checked_div`)
- **`std/io`** (`Only: alloc, io`): `std/io/console` (`print`, `println`, `print_i64`, `println_i64`, `print_kv`)
- **`std/time`** (`Only: clock`): `std/time/clock` (`now_ms`, `elapsed_ms`, `deadline_reached`)
- **`std/rand`** (`Only: rng`): `std/rand/prng` (`next_i64`, `next_bounded`, `next_range`)
- **`std/async`** (`Only: alloc, async`): `std/async/stream` (`open`, `send`, `recv`, `close`, `buffered`, `is_closed`, `is_drained`, `send_with_backpressure`, `pipe_n` over bounded backpressured `SimChan` / WASI 0.3 `stream<list<u8>>`)
- **`std/fs`** (`Only: alloc, fs`): `std/fs/file` (`exists`, `read_bytes`, `write_bytes`, `delete`, `read_or_default`, `write_and_verify`, `copy_file`, `append_line` over virtualized `SimFs`)
- **`std/http`** (`Only: alloc, async, http`): `std/http/client` (`get`, `post`, `last_status`, `is_ok`, `is_retryable`, `get_or_default`, `get_with_retry`, `race_get` over virtualized `SimHttp` with host allowlist confinement and virtual latency racing)
- **`std/db`** (`Only: alloc, db`): `std/db/store` (`has`, `get`, `put`, `delete`, `get_or_default`, `put_if_absent`, `put_and_verify`, `compare_and_swap` over virtualized `SimDb` with tenant prefix confinement)
- **`std/net`** (`Only: alloc, async, net`): `std/net/socket` (`connect`, `send`, `recv`, `close`, `request_reply`, `send_with_retry`, `race_connect` over virtualized `SimNet` with `host:port` allowlist confinement and DST packet-drop injection)
- **`std/sim`** (`Only: alloc, rng`): `std/sim/world` (deterministic discrete-event simulation world)

---

## 3. Distribution & Polyglot Interop

Because `.trn.md` exports standard **WebAssembly Interface Types (`.wit`)**, Terrane does not require a bespoke centralized package registry:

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

1. **Local Multi-Module Plates & `std` Meta-Plate:** **Shipped** (`_plate.trn.md`, `## Dependencies`, BLAKE3 Merkle pinning, capability attenuation, call-graph tree-shaking, modular Z3 proofs, `terrane plate inspect/verify`, and `std` bundling `std/core` + `std/alloc`).
2. **Component Composition:** Link pre-compiled polyglot `.wasm` components + `.trn.md` boundaries via WIT / `wasm-compose` (zero diamond-dependency conflicts).
3. **OCI Registry Fetch & Lockfile:** Pull hash-pinned Plates and Wasm Components from OCI registries (`ghcr.io` / `wkg`) with deterministic local caching.
