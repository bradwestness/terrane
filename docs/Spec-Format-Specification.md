# Executable Markdown Specification (`.trn.md`) — Formal Reference

**Status:** Working Draft `v0.1` (Normative Reference)  
**Scope:** Core Language-Agnostic Behavioral Specification + Terrane WebAssembly Profile (`terrane-wasm-v0.1`)

This document is the complete, normative specification for **Executable Markdown** (`.trn.md` module specs and `_plate.trn.md` package/plate manifests). It is structured in two clean layers so the core format can be adopted independently as an open standard across runtimes, verifiers, and host languages:

1. **Core Specification (Sections 1–9):** Language- and runtime-agnostic human-readable specifications covering capabilities, dependencies, constants, type invariants, BDD behavioral contracts, typed examples, fuzz properties, deterministic simulations, executable Mermaid diagrams, and negative test suites.
2. **Terrane WebAssembly Profile (Section 10):** Optional extensions for WebAssembly resource budgets (`## Limits`), arithmetic overflow proof modes, executable entrypoints (`## Entrypoint`), declarative HTTP routing (`## Routes`), BLAKE3 Merkle pinning, and WIT export.

For a quick tutorial overview, see [[Human Spec Format (.trn.md)|Spec-Format]].

---

## 1. Conformance & Terminology

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHOULD**, **SHOULD NOT**, and **MAY** in this document are to be interpreted as described in RFC 2119.

- **Specification Document:** A UTF-8 Markdown file (`<name>.trn.md`) declaring the public behavioral boundary of a single module or test suite.
- **Manifest Document:** A UTF-8 Markdown file named `_plate.trn.md` declaring directory-level capability ceilings, resource limits, dependencies, and included sub-packages.
- **Implementation Artifact:** Any target-language implementation checked against a Specification Document (in Terrane, `<plate>/.trn/<name>.trn`).
- **Verifier / Oracle:** A conforming toolchain (`terrane verify`) that parses a Specification Document, validates an Implementation Artifact against every declared rule, and emits a deterministic pass/fail verdict with machine-readable diagnostics.

---

## 2. Lexical Rules & Document Encoding

1. **Encoding:** Documents **MUST** be valid UTF-8. A leading UTF-8 BOM (`0xEF 0xBB 0xBF`) **MUST** be ignored if present.
2. **Line Endings:** Both LF (`\n`) and CRLF (`\r\n`) **MUST** be accepted equivalently.
3. **Markdown Compatibility:** Every conforming document **MUST** render cleanly under GitHub Flavored Markdown (GFM). All executable constructs use standard Markdown headings (`#`–`####`), unordered bullet lists (`- ...`), inline code spans (`` `...` ``), GFM pipe tables, and fenced code blocks (`` ``` ``).
4. **Canonical Heading Hierarchy:**
   - **`H1` (`# <name>`):** Exactly one document header declaring the module or manifest identifier.
   - **`H2` (`## <Section>`):** Top-level specification sections. Duplicate `H2` sections of the same kind (other than multiple `## Sequence: <label>` sections) **MUST** be rejected.
   - **`H3` (`### \`<signature>\``):** Exported function declarations under `## Behavior`, or test declarations under `## Tests`.
   - **`H4` (`#### <Subsection>`):** Per-function executable verification subsections (`#### Case`, `#### Fuzz`, `#### Simulate`, `#### State Machine`, `#### Sequence`).
5. **Identifiers & Qualified Names:**
   - Unqualified identifier: `[A-Za-z_][A-Za-z0-9_]*`
   - Module / Plate path: slash-separated segments `[A-Za-z0-9_-]+(/[A-Za-z0-9_-]+)*`
   - Cross-plate qualified type: `<namespace>::<TypeName>` (e.g., `html::HtmlBuilder`, `std/alloc/vec::VecI64`).
6. **Docstrings:** Free-form Markdown prose paragraphs appearing directly under `# <name>` (before the first `H2`) or directly under `### \`fn(...)\`` (before the first bullet/table/`H4`) **SHOULD** be captured into the parsed AST as module and function documentation.
7. **Unclosed Fences & Unknown Directives:** An unclosed triple-backtick code fence or an unrecognized `H2`/`H4` section heading or directive key **MUST** produce a parse error with 1-based `line:col` coordinates.

---

## 3. Document Structure (Core Layer)

```ebnf
Document       = Title [ Prose ] { TopSection } ;
Title          = "# " ModulePath [ " " VersionTag ] NL ;
TopSection     = PermissionsSec
               | DependenciesSec
               | ConstantsSec
               | InvariantsSec
               | IncludesSec          (* Manifest only *)
               | BehaviorSec
               | TestsSec
               | ExpectFailureSec
               | TopologySec
               | SequenceSec
               | ProfileExtensionSec ; (* Section 10 *)
```

A module specification **MUST** contain at most one of `## Behavior` or `## Tests`. A specification using `## Tests` is classified as a **Test Suite** (`is_test_spec = true`).

---

## 4. Capability & Dependency Sections

### 4.1 `## Permissions`

Declares the static capability boundary of the module (or monotonic ceiling of a `_plate.trn.md` manifest). Every function in the implementation—including private helpers and transitively linked dependencies—**MUST** remain within the effective capability set.

```markdown
## Permissions
- Only: `alloc, io`
```

Accepted directives (case-insensitive keys):

| Directive | Aliases | Semantics |
| :--- | :--- | :--- |
| `- Only: <list>` | — | Allowlist **and** implicit denylist of all unlisted capabilities. |
| `- Allow: <list>` | `Allows` | Adds capabilities to the explicit allowlist. |
| `- Deny: <list>` | `Denies`, `Forbid`, `Forbids` | Explicitly forbids listed capabilities (takes precedence over allow). |

Standard capability tokens (case-insensitive):

| Canonical Effect | Accepted Aliases | Meaning |
| :--- | :--- | :--- |
| *(empty)* | `none`, `pure` | Zero effects; strictly pure computation. |
| `alloc` | `memory` | Bounded deterministic memory allocation. |
| `io` | `i/o` | Standard console output/input. |
| `alloc` + `io` | `console` | Shorthand expanding to `alloc, io`. |
| `clock` | `time` | Deterministic / virtualizable wall or monotonic clock. |
| `rng` | `random` | Seeded pseudo-random number generation. |
| `async` | — | Structured concurrency (`join`, `race`, bounded channels). |
| `fs` | `filesystem` | Path-confined filesystem access. |
| `http` | — | Allowlisted outbound HTTP client or HTTP server capability. |
| `db` | `database` | Prefix-confined key-value / transactional storage. |
| `net` | `network`, `sockets` | Address-confined network sockets. |
| `smt` | — | SMT solver invocation (host-confined). |
| `wasm` | — | Nested WebAssembly execution (host-confined). |

**Monotonic Inheritance:** When a leaf spec sits inside one or more directories containing `_plate.trn.md` manifests, the verifier **MUST** compose manifests outermost-first. A child manifest or leaf spec **MAY** narrow permissions (fewer allowed effects, more denied effects) and **MUST NOT** widen them. If a leaf omits `## Permissions`, it inherits the effective manifest policy.

### 4.2 `## Dependencies`

Declares external package/plate dependencies with optional **capability attenuation** and **content-hash pinning**.

```markdown
## Dependencies
- `std` (allow: `alloc`)
- `std/html` #a1b2c3d4 (allow: `alloc`)
```

```ebnf
DepBullet = "- " "`" PlatePath "`" [ " #" HexDigest ] [ " (allow: " CapList ")" ] ;
```

- **Attenuation (`allow:`):** Every transitively invoked function imported from that dependency **MUST** stay within the specified capability subset, which itself **MUST** be a subset of the consumer's effective `## Permissions`.
- **Hash Pinning (`#<hex>`):** Optional lowercase hex prefix (`>= 8` hex digits or full 64-digit BLAKE3 Merkle digest). The verifier **MUST** fail if the resolved dependency's deterministic Merkle root does not start with the pinned prefix.

### 4.3 `## Includes` (Manifests Only)

Used in `_plate.trn.md` meta-plates to bundle child sub-plates into a single logical package namespace:

```markdown
## Includes
- `std/core`
- `std/alloc`
- `std/html`
```

Cyclic `## Includes` or `## Dependencies` graphs **MUST** be rejected.

---

## 5. Constants, Types & Invariants

### 5.1 Type System

Signatures in `## Behavior` and `## Tests` support both human-friendly aliases and explicit bit-width names:

| Spec Type | Canonical Type | Notes |
| :--- | :--- | :--- |
| `int`, `i64` | `i64` | Signed 64-bit integer. |
| `i32` | `i32` | Signed 32-bit integer. |
| `float`, `f64` | `f64` | IEEE 754 binary64 floating point. |
| `bool` | `bool` | Boolean (`true` / `false`). |
| `bytes`, `text`, `string`, `str` | `bytes` | Immutable or owned byte slice / UTF-8 text. |
| `buf`, `list`, `buffer` | `buf` | Indexed 64-bit integer buffer. |
| `unit`, `()` | `unit` | Empty return value. |
| `TypeName` | User struct / enum | Declared in the module implementation. |
| `ns::TypeName` | Cross-plate struct / enum | Declared in an imported dependency plate. |

### 5.2 `## Constants`

Declares module-wide named constants substituted across contracts (`Given`/`When`/`Returns`), `#### Fuzz` generator ranges, inline example tables, and `#### Case` blocks:

```markdown
## Constants
- `MAX_LEN = 1024`
- `GREETING = "Hello, Terrane!\n"`
- `DEFAULT_TIMEOUT = 0x1000`
```

### 5.3 `## Invariants`

Declares structural invariants bound to named struct types:

```markdown
## Invariants
- `HtmlBuilder`: `depth >= 0 and (tag_open == 0 or tag_open == 1) and (tag_open == 1 implies depth >= 1)`
```

**Normative Semantics:**
1. Field identifiers inside an invariant expression resolve directly to fields of the named struct (e.g., `depth` -> `param.depth`).
2. For **every function** in the module—both exported functions under `## Behavior` **and** non-exported internal helpers—and for **every linked consumer** importing the struct type (including cross-plate `ns::Type` parameters/returns):
   - Every input parameter of type `T` automatically assumes `T`'s invariant(s) as preconditions (`req`).
   - Every return value of type `T` and every mutable (`mut`) parameter of type `T` automatically requires `T`'s invariant(s) as postconditions (`ens`) proved by the solver.
3. Referencing an unknown struct name in `## Invariants` **MUST** fail verification.

---

## 6. Behavioral Contracts (`## Behavior`)

Functions listed under `## Behavior` define the module's **entire public API** (spec-driven visibility). Any function in the implementation not listed under `## Behavior` is private and **MUST NOT** be exported across module/plate boundaries.

### 6.1 Function Declaration (`H3`)

```markdown
### `clamp(x: int, lo: int, hi: int) -> int`

Clamps `x` into the closed interval `[lo, hi]`.

- Param `x`: Input value to bound.
- Param `lo`: Inclusive lower bound.
- Param `hi`: Inclusive upper bound.

- Given `lo <= hi`
- Returns `lo <= result <= hi`
- When `lo <= x <= hi`, returns `result == x`
```

- **Reserved Name Rule:** No parameter may be named `result` (prevents variable capture in postconditions).
- **Signature Parity:** The verifier **MUST** verify exact parameter count, parameter types, and return type against the implementation.
- **Anti-Cheat Contract Overlay:** Before running the formal solver, the verifier **MUST** overlay the spec's preconditions (`Given`) and postconditions (`Returns` / `When`) as authoritative onto the implementation, ensuring an implementation cannot pass by weakening postconditions or silently adding stronger preconditions.

### 6.2 Contract Bullets (BDD Style)

| Clause | Semantics | Lowered Form |
| :--- | :--- | :--- |
| `- Given \`<expr>\`` | Precondition assumed on entry. | `(req <expr>)` |
| `- Returns \`<expr>\`` | Unconditional postcondition proved on exit. | `(ens <expr>)` |
| `- Then \`<op> <rhs>\`` | Shorthand postcondition on `result` (e.g. ``- Then `>= 0` ``). | `(ens (result <op> <rhs>))` |
| `- When \`<cond>\`, returns \`<post>\`` | Conditional postcondition (`then` accepted as alias for `returns`). | `(ens (implies <cond> <post>))` |

### 6.3 Contract Expression Grammar & Precedence

From **highest** to **lowest** precedence:

| Prec. | Category | Syntax | Notes |
| :---: | :--- | :--- | :--- |
| 1 | Primary | `<int>`, `true`, `false`, `<ident>`, `(<expr>)`, `if <c> then <a> else <b>` | Also built-ins below. |
| 2 | Postfix | `<expr>.<field>` | Struct field access (left-associative). |
| 3 | Unary | `!`, `not`, `-` | Logical negation and unary minus. |
| 4 | Multiplicative | `*`, `/`, `%` | Left-associative. |
| 5 | Additive | `+`, `-` | Left-associative. |
| 6 | Relational / Predicates | `==`, `!=`, `<`, `<=`, `>`, `>=` (chainable); `<e> is [not] <Variant>`; `<e> between <lo> and <hi>` | Chained comparisons (`0 <= x <= n`) desugar to `0 <= x and x <= n`. |
| 7 | Conjunction | `and`, `&&` | Left-associative. |
| 8 | Disjunction | `or`, `\|\|` | Left-associative. |
| 9 | Implication | `implies`, `=>` | Right-associative. |

**Built-in Contract Primitives:**

| Primitive | Signature / Form | Semantics |
| :--- | :--- | :--- |
| `len(x)` | `(bytes \| buf) -> int` | Length of byte slice or integer buffer (`>= 0`). |
| `tag(e)` | `(Enum) -> int` | Zero-based discriminant tag of an enum value. |
| `old(e)` | `(expr) -> T` | Pre-state value of a `mut` parameter or field (valid in `Returns` / `When` only). |
| `is(e, Variant)` | `(Enum, Ident) -> bool` | Functional equivalent of `e is Variant`. |
| `load(b, i)` | `(buf, int) -> int` | Element `i` of an integer buffer. |
| `load_u8(s, i)` | `(bytes, int) -> int` | Unsigned byte (`0..=255`) at offset `i` of a byte slice. |
| `forall(i, lo, hi, body)` | Bounded universal quantifier | Holds iff `body` holds for every integer `i` with `lo <= i < hi`. |

---

## 7. Executable Examples, Fuzzing & Simulation

### 7.1 Inline Example Tables

Any GFM pipe table placed directly under `### \`fn(...)\`` is executed as concrete acceptance scenarios.

- Column headers **MUST** name the function parameters plus `returns` (for non-`unit` functions), and **MAY** include special columns:
  - `seed`: Deterministic virtual RNG/clock seed (`int`).
  - `stdout`: Expected exact UTF-8 standard output (`bytes` literal).

**Typed Cell Value Grammar:**

| Type | Syntax | Examples |
| :--- | :--- | :--- |
| `int` / `i32` / `i64` | Decimal or `0x`/`-0x` hex (optional `_` / `,` separators) | `0`, `-42`, `0xFF_00` |
| `float` / `f64` | Decimal floating point | `3.14`, `-0.5` |
| `bool` | Boolean keyword | `true`, `false` |
| `bytes` | `"..."` (UTF-8) or `b"..."` (raw bytes); escapes `\n`, `\r`, `\t`, `\0`, `\"`, `\\`, `\|`, `\xNN` | `"hi\n"`, `b"\x34\x12"` |
| `buf` | `[v1, v2, ...]` | `[]`, `[1, -2, 3]` |
| `enum` | `Variant` or `Variant(arg1, ...)` | `Pending`, `Ok(42)` |
| `struct` | `Type { f1: v1, ... }` or `{ f1: v1, ... }` | `Point { x: 1, y: 2 }` |
| `unit` | `unit` | `unit` |

### 7.2 Multi-Line `#### Case: <label>` & `@file(...)` Fixtures

For multi-line text/HTML/JSON payloads or external fixture files:

````markdown
#### Case: escaped markup
- `input`:
```text
<script>alert("x")</script>
```
- `returns`: `@file("fixtures/escaped.html")`
````

- `@file("<rel-path>")` loads raw bytes relative to the specification directory. Absolute paths and `..` parent-directory traversal **MUST** be rejected.

### 7.3 Deterministic Fuzz Properties (`#### Fuzz`)

```markdown
#### Fuzz (25 runs, `s`: bytes(0..=32), `k`: int(1..=25))
- `decrypt(encrypt(s, k), k) == s`
```

- Runs `N` deterministic seeded samples (`1 <= N <= 10,000`), always including range boundary endpoints (`lo`, `hi`, empty slice).
- Supported generators:
  - `int(lo..=hi)` — uniform signed 64-bit integer in `[lo, hi]`.
  - `bytes(lo..=hi)` — arbitrary byte slice with length in `[lo, hi]`.
  - `ascii(lo..=hi)` — printable ASCII byte slice with length in `[lo, hi]`.
  - `buf(len_lo..=len_hi, val_lo..=val_hi)` — integer buffer with length and element ranges.
- Each bullet is a single-backtick boolean or relational assertion (`==`, `!=`, `<`, `<=`, `>`, `>=`) evaluated over exported functions. On failure, the verifier **MUST** report the concrete counterexample inputs and seed.

### 7.4 Multi-Seed Chaos Simulation (`#### Simulate`)

```markdown
#### Simulate (50 seeds, seed_start: 1000)
- `run_broker(8, 25, 40, 20) == 8`
```

- Sweeps `N` sequential seeds (`seed_start .. seed_start + N`, default `seed_start = 1`, `1 <= N <= 10,000`).
- **Replay Determinism Gate:** The verifier **MUST** execute the first seed twice and assert bit-identical `(return_value, stdout, resource_metrics)`.
- On failure, the verifier **MUST** emit the failing `seed` witness for single-seed deterministic replay.

---

## 8. Executable Mermaid Diagrams

All Mermaid blocks use standard fenced ```` ```mermaid ```` code blocks so they render natively in Markdown viewers while acting as executable verification gates.

### 8.1 Exhaustive State Machines (`#### State Machine`)

Declared under a `(state: StateEnum, event: EventEnum)` function using `stateDiagram-v2` (or `stateDiagram`):

- Optional directives above the fence:
  - `- Terminal check: \`<fn_name>\`` — verifies `fn(s) == true` iff `s --> [*]` is drawn.
  - `- Accepted: \`<Variant>\`` / `- Rejected: \`<Variant>\`` — explicit result enum variant overrides.
- **Closed-World Verification:** The verifier **MUST** execute the full `|StateEnum| x |EventEnum|` Cartesian product: every drawn `From --> To : Event` edge **MUST** transition to `To`, and every omitted pair **MUST** be rejected.

### 8.2 Multi-Step Sequences (`## Sequence: <label>` / `#### Sequence: <label>`)

Uses `sequenceDiagram` with optional `- Seed: <N>`:
- Call arrow: `A->>B: fn(arg1, ...)`
- Expected return arrow: `B-->>A: <TypedVal | _ | any>`
- Optional stdout assertion: `Note right of B: stdout "..."` (or `Note over ...`).

### 8.3 Closed-World Package Topology (`## Topology`)

Uses `flowchart LR|RL|TB|TD|BT` with capability edge labels (`nodeA -->|alloc, io| nodeB`):
- **Closed-World Parity:** Every dependency declared in `## Dependencies` **MUST** appear with its exact capability set, no undeclared edges **MAY** appear, no forbidden capability **MAY** appear, and the graph **MUST** be acyclic.

---

## 9. Native Test Suites (`## Tests` & `## Expect Failure`)

Test specifications live in dedicated test modules (e.g., `<plate>/tests/*_suite.trn.md`) rather than mixing test code into production modules.

1. **`## Tests`:** Declares zero-argument (or parameterless test entry) test functions `### \`test_<name>() -> bool\`` (or `-> unit`). Test specs are excluded from production builds and `.wit` exports.
2. **`## Expect Failure`:** Declares a negative verification test asserting that an intentionally defective module fails at a specific pipeline stage:

```markdown
## Expect Failure
- Stage: `proof`
- Contains: `html_finish`
```

Valid stages: `check`, `capabilities`, `dependencies`, `export`, `proof`, `budget`, `scenario`, `simulate`. The test passes **iff** verification fails at the declared stage and (if `Contains` is present) the diagnostic message contains the exact substring.

---

## 10. Terrane WebAssembly Profile (`terrane-wasm-v0.1`)

The following optional sections extend the Core Specification for WebAssembly compilation, bare-metal resource ceilings, and HTTP routing. Conforming non-Wasm tools implementing only the Core Layer **MAY** ignore or warn on profile extensions they do not support.

### 10.1 `## Limits`

Declares hard resource and arithmetic ceilings enforced statically and at runtime:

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
| `- Fuel:` | `Instructions` | `<= <N>` (commas/underscores allowed) |
| `- Overflow:` | `SMT mode`, `Arithmetic` | `checked` (prove no 64-bit signed overflow), `bv64` (`wrapping`, 64-bit bitvectors), `int` (`unbounded`, mathematical integers) |

**Named Profiles:**

| Profile | Wasm Size | Memory (Arena) | Fuel | Overflow |
| :--- | ---: | ---: | ---: | :--- |
| `embedded` | `4 KB` | `4 KB` | `10,000` | `checked` |
| `standard` | `64 KB` | `1 MB` | `1,000,000` | `checked` |
| `heavy` | `128 KB` | `16 MB` | `50,000,000` | `checked` |

Explicit limits in the same section override the profile's default for that dimension. Like `## Permissions`, `## Limits` compose **monotonically** from ancestor `_plate.trn.md` manifests: a child spec may only tighten numeric ceilings, never widen them.

### 10.2 `## Entrypoint`

Declares an executable application's startup function (for `terrane run` / `terrane build`):

```markdown
## Entrypoint
- `main`
```

### 10.3 `## Routes`

Declares an HTTP Plate's static routing table (served by `terrane serve` and validated against `## Behavior` handlers):

```markdown
## Routes
- `GET /` -> `handle_index`
- `POST /items/:id` -> `handle_update`
- `GET /static/*` -> `handle_static`
```

- Supported HTTP methods: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`.
- Paths **MUST** start with `/` and contain no spaces; `:name` segments bind typed route parameters, and `headers: bytes` / `body: bytes` / `query: bytes` bind request components by parameter name.
- Every handler **MUST** be exported under `## Behavior` and return a validated `std/http/server` response envelope (`bytes`).

### 10.4 WebAssembly Interface Types (`.wit`) Mapping

Every verified `.trn.md` spec maps deterministically to a documented `.wit` world (`terrane wit`):
- Module path `a/b/c` -> `package a:b-c@0.1.0;`
- Prose docstrings & `- Param` descriptions -> `///` WIT doc comments.
- Types: `i32` -> `s32`, `i64`/`int` -> `s64`, `f64`/`float` -> `f64`, `bool` -> `bool`, `bytes` -> `list<u8>`, `buf` -> `list<s64>`.

---

## 11. Verification Pipeline & Diagnostic Contract

A conforming verifier **MUST** execute verification gates in the following logical order, short-circuiting on failure (unless `## Expect Failure` matches the failing stage):

1. `parse` — Parse `.trn.md` and ancestor `_plate.trn.md` manifests; enforce monotonic ceilings.
2. `dependencies` — Resolve `## Dependencies`, verify BLAKE3 hash pins, detect cycles, enforce capability attenuation, and validate `## Topology`.
3. `check` — Static type, ownership, effect, and typed-hole checking of the implementation.
4. `capabilities` — Enforce effective `## Permissions` allowlist/denylist across all functions.
5. `export` — Verify `## Behavior` / `## Routes` signatures and strip non-exported symbols.
6. `proof` — Overlay spec contracts and `## Invariants` (including internal helpers and linked dependencies); discharge every proof obligation via SMT solver (Z3).
7. `budget` — Emit/validate binary artifact and enforce `Wasm size` ceiling.
8. `scenario` — Execute inline example tables, `#### Case` blocks, `#### State Machine` Cartesian products, `## Sequence` traces, and `#### Fuzz` sweeps while enforcing `Fuel` and `Memory` ceilings.
9. `simulate` — Execute `#### Simulate` multi-seed chaos sweeps and replay-determinism checks.

Diagnostics emitted for machine/agent consumption (e.g., `terrane verify --json` or MCP `terrane_verify_spec`) **MUST** return a JSON object containing at minimum: `passed` (`bool`), `stage` (`string`), `message` (`string`), and—whenever falsified by SMT, fuzzing, or simulation—a concrete `witness` object naming the failing inputs or `seed`.
