# Human Spec Format (`.trn.md`)

In Terrane, humans do not review parenthesized `.trn` implementation bodies. Instead, humans author and audit concise **Executable Markdown (`.trn.md`)** boundary specifications verified mechanically by `terrane verify`.

`.trn.md` renders natively on GitHub PRs, Wiki, and editors with Markdown tables, prose notes, human byte units (`1 KB`, `8 KB`), chained comparisons (`0 <= n <= 1024`), executable Mermaid diagrams, and multi-seed simulation sweeps—compiling directly into the canonical `Spec` AST for Z3 + Wasmtime enforcement and `.wit` world export.

---

## Core Syntax (`.trn.md`)

```markdown
# arena_sum

Allocates a linear-memory arena buffer of `n` elements, fills `1..=n`, and returns the total sum.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 8 KB
- Fuel: <= 60,000

## Functions

### `fill_and_sum(n: int) -> int`

Allocates an `n`-element arena buffer, populates `1..=n`, and returns their arithmetic sum.

- Param `n`: Number of elements to allocate and sum (`0..=1024`).

#### Contracts
- Given `0 <= n <= 1024`
- Returns `>= 0`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 10 | 55 |

#### Fuzz (25 runs, `n` from 0 to 1024)
- `fill_and_sum(n)` == `n * (n + 1) / 2`
```

Key readability conveniences in `.trn.md`:
- **Clear heading hierarchy & docstrings:** Top-level sections (`## Permissions`, `## Dependencies`, `## Constants`, `## Limits`, `## Behavior` / `## Functions`, `## Topology`) sit at `H2`, exported functions sit under `## Behavior` / `## Functions` at `H3` (`### \`fn(params...) -> ret\``), and per-function subsections (`#### Contracts`, `#### Examples`, `#### Case`, `#### State Machine`, `#### Simulate`, `#### Fuzz`, `#### Property`) sit at `H4`. Markdown example tables can also be placed directly under `### \`fn(...)\`` without a `#### Examples` subheading. Prose paragraphs under `# <name>` and `### \`fn(...)\``, plus `- Param \`name\`: ...` bullets, are captured into the canonical `Spec` AST to generate Rustdoc-style API documentation (`terrane doc`) and `///` doc comments in exported `.wit` worlds (`terrane wit`).
- **Spec-driven visibility (no `pub`/`priv` keywords in `.trn`):** Functions listed under `## Behavior` / `## Functions` in `<module>.trn.md` are the module's **public API** (exported in `.wasm` when compiled against a spec, callable across Plates, emitted to `.wit`, and documented by `terrane doc`). All other `(fn ...)` definitions in `<module>.trn` are **private module helpers**—still Z3-proved and capability-checked, but encapsulated so agents can freely refactor internals without breaking downstream Plates.
- **Human-friendly permissions:** `Only: pure` (`none`), `Only: console` (`alloc, io`), `time` (`clock`), `filesystem` (`fs`), `database` (`db`), `network`/`sockets` (`net`), `random` (`rng`), `async`, `http`, `alloc`—automatically allowing listed capabilities and denying everything else.
- **Type aliases:** `int` (`i64`), `float` (`f64`), `text`/`string`/`str` (`bytes`), and `list`/`buffer` (`buf`) alongside `i32`/`i64`/`f64`/`bool`/`unit`/`buf`/`bytes`.
- **Readable contracts & expressions:** Preconditions accept `Given`/`Requires`/`Assumes`; postconditions accept `Returns`/`Ensures`/`Always returns`/`Guarantees`/`Always` (with shorthand `Returns >= 0` → `result >= 0`). Expressions support plain-English `and`, `or`, `not`, `implies`, `x between lo and hi`, and `state is Variant` / `state is not Variant` alongside `&&`, `||`, `!`, `=>`, chained comparisons (`0 <= a <= max`), struct field access (`v.count`, `len(v.data)`), and slice quantifiers (`forall(i, 0, len(result), load(result, i) == 0)`).
- **Optional named resource profiles (`Profile:`):** Instead of specifying raw byte/fuel limits on every leaf spec, declare `- Profile: embedded` (`4 KB` Wasm / `4 KB` memory / `10,000` fuel / `checked` overflow), `- Profile: standard` (`64 KB` / `1 MB` / `1,000,000` / `checked`), or `- Profile: heavy` (`128 KB` / `16 MB` / `50,000,000` / `checked`) once in `_plate.trn.md` (with any explicit `Wasm size:`, `Memory:`, `Fuel:`, or `Overflow: checked | bv64 | int` overriding that individual field).
- Standard Markdown tables under `#### Examples`, integer ranges (`0..=1024` or `from 0 to 1024`) under `#### Fuzz`, and structured multi-variable corpus/mutation generators (`s: bytes len 0..=64`, `s: ascii len 0..=32`, `xs: buf len 0..=16, elem -50..=50`, `k in 0..=25`) with round-trip or differential rules (`decrypt(encrypt(s, k), k) == s`, `fast_sum(s) == ref_sum(s)`) under `#### Property`.

### Generating Rustdoc-Style API Docs (`terrane doc`)

Run `terrane doc` on any specs directory to emit a self-contained, searchable static HTML documentation site (including Plate indexes, effective `_plate.trn.md` ceilings, capability/budget badges, function signatures, prose docs, parameter tables, Z3 contracts, examples, and live Mermaid diagrams):

```bash
terrane doc -o ./api-docs
```

Every `.trn.md` spec also exports documented WebAssembly Interface Types (`/// ...` comments) via:

```bash
terrane wit plates/examples/arena_sum.trn.md
```

### Rich Typed `### Examples` Tables

Markdown `### Examples` tables support quote- and escape-aware cells across every Terrane value type, plus optional `seed` and `stdout` columns for deterministic side-effectful functions:

| Type | Cell Syntax | Examples |
| :--- | :--- | :--- |
| `int` / `i32` / `i64` | Decimal or `0x`/`-0x` hex (with `_`/`,` separators) | `42`, `-10`, `0xFFFF_FFFF` |
| `bool` | Boolean literal | `true`, `false` |
| `bytes` | UTF-8 string (`"..."`) or raw bytes (`b"..."`) with `\n`, `\r`, `\t`, `\0`, `\"`, `\|`, `\xNN` | `"Hello, Terrane!\n"`, `"a|b"`, `b"\xFF\xFE"` |
| `buf` | Bracketed `i64` array | `[]`, `[10, 20, 0x0A]` |
| `enum` (unit or payload) | Variant name or `Variant(args...)` | `Pending`, `Applied(Authorized)`, `Ok(7)`, `Err(2)` |
| `struct` | Named or anonymous record | `Point { x: 1, y: 2 }`, `{ x: 0, y: 0 }` |
| `unit` | Unit literal | `unit` |
| Special columns | Optional `seed` (virtual RNG/clock seed) and `stdout` (exact UTF-8 output) | `\| times \| returns \| stdout \|` |

```markdown
## `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- Returns: `tag(state) >= 3 => is(result, Rejected)`

### Examples
| state | event | returns |
| --- | --- | --- |
| Pending | Authorize | Applied(Authorized) |
| Shipped | Cancel | Rejected(1) |
```

### Spec `## Constants`, Multi-Line `### Case` Blocks & `@file(...)` Fixtures

Specs can declare shared constants in `## Constants` (reused in `Given`/`Returns` contracts, `### Fuzz` ranges, `### Examples` tables, and `### Case` blocks), plus named multi-line `### Case` blocks with fenced code payloads and safe relative `@file("path")` fixtures (absolute paths and `..` traversal are rejected):

````markdown
## Constants
- `MAX_TIMES = 10`
- `GREETING = "Hello, Terrane!\n"`

## `shift_ascii(src: bytes, shift: int) -> bytes`
### Case: multiline ROT13
- `shift`: `13`
- `src`:
```text
Hello, Terrane!
Line two.
```
- `returns`:
```text
Uryyb, Greenar!
Yvar gjb.
```

### Case: external fixture
- `shift`: `0`
- `src`: `@file("examples/.trn/hello_world.trn")`
- `returns`: `@file("examples/.trn/hello_world.trn")`
````

---

## Executable Mermaid State Machines (`### State Machine`)

Any exported `(state: StateEnum, event: EventEnum)` transition function can include a `### State Machine` subsection containing a standard GitHub-rendered ```` ```mermaid ```` `stateDiagram-v2` block:

````markdown
## `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- Returns: `tag(state) >= 3 => is(result, Rejected)`

### State Machine
- Terminal check: `is_terminal`

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Authorized : Authorize
    Pending --> Cancelled : Cancel
    Authorized --> Captured : Capture
    Authorized --> Cancelled : Cancel
    Captured --> Shipped : Ship
    Captured --> Refunded : Refund
    Shipped --> [*]
    Cancelled --> [*]
    Refunded --> [*]
```
````

Terrane treats the Mermaid diagram as a **closed-world, exhaustive specification**:
- Every state and event name is validated against the module's unit `enum` definitions (`OrderState`, `OrderEvent`).
- Terrane executes the entire `|StateEnum| × |EventEnum|` Cartesian product on the compiled `.wasm` module:
  - Every drawn `From --> To : Event` edge must transition to `To` (supporting tagged result enums like `Applied(To)`/`Rejected(_)`, direct `-> StateEnum` returns, and `-> int` state-tag/negative-code returns).
  - Every **omitted** `(State, Event)` pair must be **rejected** (preventing undocumented backdoor transitions).
  - If `- Terminal check: <fn>` is given, every `State --> [*]` state must return `true` and every other state `false`.
- Optional `- Accepted: <Variant>` and `- Rejected: <Variant>` directives override automatic variant detection when a result enum has multiple payload variants carrying `StateEnum`.

## Executable Mermaid Sequences (`## Sequence` / `### Sequence`) & Topologies (`## Topology`)

In addition to `stateDiagram-v2` FSMs, `.trn.md` executes two more GitHub-rendered Mermaid diagram types:

### Multi-Step Interaction Traces (`sequenceDiagram`)
Use top-level `## Sequence: <label>` (calling across multiple exports) or function-level `### Sequence: <label>` with optional `- Seed: <N>`:

````markdown
## Sequence: end-to-end order fulfillment trace
```mermaid
sequenceDiagram
    participant Client
    participant OrderFSM
    Client->>OrderFSM: step_order(Pending, Authorize)
    OrderFSM-->>Client: Applied(Authorized)
    Client->>OrderFSM: is_terminal(Authorized)
    OrderFSM-->>Client: false
```
````

- Executes every `A->>B: fn(args...)` / `B-->>A: expected` pair in order against the compiled `.wasm`, checking typed returns (`_` / `any` skips return check), optional `Note ...: stdout "..."` output assertions, and resource budgets.

### Closed-World Plate Topologies (`flowchart`)
Use top-level `## Topology` with a `flowchart LR|TB|TD|RL|BT` block to visually document and verify Plate dependencies and capability attenuation:

````markdown
## Topology
```mermaid
flowchart LR
    world["std/sim/world"] -->|alloc| std_alloc["std/alloc"]
    world -->|rng| std_rand["std/rand"]
```
````

- Enforces **closed-world parity** with `## Dependencies` (every declared dependency must appear in the diagram with its exact capability set, and no undeclared edges are permitted), rejects capabilities forbidden by `## Permissions`, and rejects cyclic dependency graphs.

## Multi-Seed Chaos Simulation (`### Simulate`)

For side-effectful or distributed systems built on `std/sim/world` or `std/rand/prng`, add a `### Simulate` subsection under any exported function to sweep sequential deterministic seeds and assert invariants across every schedule:

```markdown
## `run_retry_broker(jobs: int, drop_pct: int, dup_pct: int, fail503_pct: int) -> int`

### Simulate (50 seeds, seed_start: 1000)
- `run_retry_broker(10, 0, 60, 0)` == `10`
- `run_retry_broker(8, 25, 40, 20)` == `8`
- `run_retry_broker(8, 50, 50, 40)` >= `0`
```

- Runs `N` sequential seeds (`seed_start .. seed_start + N`, default `seed_start = 1`, `1 <= N <= 10,000`).
- Automatically runs the first seed twice and asserts bit-identical `(return_val, stdout, fuel_consumed, arena_bytes_used)` replay determinism.
- Supports `==`, `!=`, `<`, `<=`, `>`, and `>=` invariant checks (with full typed arguments and `## Constants`), enforcing `max_fuel` and `max_arena_bytes` on every seed.
- On failure, returns `stage: "simulate"` with `witness: { "seed": "<failing_seed>" }` for instant 1-seed replay (`terrane run --seed <failing_seed>`).

## Verification Gates (`terrane verify`)

1. **Static Check (`check`):** Verifies types, ownership modes, effects, and ensures zero unresolved typed holes remain.
2. **Capability Boundary (`capabilities`):** Every function in the module must obey both `allow` and `deny` rules.
3. **Export Signatures & Anti-Cheat Contract Overlay (`exports` + `proof`):**
   - Verifies every exported function matches arity, parameter types, and return type (forbidding reserved parameter name `result` to prevent variable-capture bypasses).
   - Overlays the spec's authoritative `requires`/`ensures` onto the module before running **Z3**—preventing an agent from cheating by weakening its own postconditions or strengthening preconditions.
4. **Wasm Size Budget (`budget`):** Emits and validates `.wasm`, enforcing `max_wasm_bytes`.
5. **Deterministic Scenarios, Seeded Properties & Resource Budgets (`scenario` + `budget`):**
   - Executes every example and seeded property (always including range endpoints) inside Wasmtime and enforces `max_fuel` and `max_arena_bytes`.

## Namespaces & Directory Policies (`_plate.trn.md`)

Large repositories can organize specs into nested directories using slash-separated namespaces (`# compiler/sexpr_lexer`) and drop an optional `_plate.trn.md` into any directory to declare **monotonic capability and budget ceilings**:

```markdown
# compiler

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 128 KB
- Fuel: <= 10,000
```

When you run `terrane verify <plates-dir>` (for example, `terrane verify plates/compiler`, or simply `terrane verify` for the whole `plates/` tree or a single-Plate root repo), Terrane resolves each spec's local `.trn/<name>.trn` implementation automatically, composes every ancestor `_plate.trn.md` outermost-first, rejects any child policy or spec that attempts to widen capabilities or budgets, and verifies each spec against its matching `.trn` module.

## Exporting `.wit`

Run `terrane wit <spec.trn.md>` to emit a standard WebAssembly Component Model `.wit` world. Hierarchical namespaces like `compiler/sexpr_lexer` map directly to `package compiler:sexpr-lexer@0.1.0;`.
