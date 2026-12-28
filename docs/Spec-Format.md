# Human Spec Format (`.trn.v.md`)

In Terrane, humans do not review parenthesized `.trn` implementation bodies. Instead, humans author and audit concise **VerifiedMark (`.trn.v.md`)** boundary specifications verified mechanically by `terrane verify`.

`.trn.v.md` renders natively on GitHub PRs, Wiki, and editors with Markdown tables, prose notes, human byte units (`1 KB`, `8 KB`), chained comparisons (`0 <= n <= 1024`), executable Mermaid diagrams, and multi-seed simulation sweeps—compiling directly into the canonical `Spec` AST for Z3 + native/WebAssembly enforcement and `.wit` world export.

> Terrane's `.trn.v.md` format implements **[VerifiedMark Core (`verifiedmark-core/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md)** and the canonical **[VerifiedMark WebAssembly Profile (`verifiedmark-wasm/0.5`)](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)**. See [[Terrane VerifiedMark Conformance|Spec-Format-Specification]] for Terrane's runtime and tooling bindings.

---

## Core Syntax (`.trn.v.md`)

```markdown
# arena_sum

Allocates a linear-memory arena buffer of `n` elements, fills `1..=n`, and returns the total sum.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 8 KB
- Fuel: <= 60,000

## Behavior

### `fill_and_sum(n: int) -> int`

Allocates an `n`-element arena buffer, populates `1..=n`, and returns their arithmetic sum.

- Param `n`: Number of elements to allocate and sum (`0..=1024`).

- Given `0 <= n <= 1024`
- Returns `result >= 0`

| n | returns |
| --- | --- |
| 0 | 0 |
| 10 | 55 |

#### Fuzz (25 runs, `n`: int(0..=1024))
- `fill_and_sum(n) == n * (n + 1) / 2`
```

Key readability conveniences in `.trn.v.md`:
- **One canonical heading hierarchy & docstrings:** Top-level sections (`## Permissions`, `## Dependencies`, `## Imports`, `## Implements`, `## Constants`, `## Limits`, `## Invariants`, `## Includes`, `## Entrypoint`, `## App`, `## Guidance`, `## Behavior`, `## State Machine`, `## Topology`, `## Sequence`) sit at `H2`, exported functions sit under `## Behavior` at `H3` (`### \`fn(params...) -> ret\``), and per-function subsections (`#### State Machine`, `#### Fuzz`, `#### Simulate`, `#### Case`, `#### Sequence`, `#### Scenario:`) sit at `H4`. Markdown example tables sit directly under `### \`fn(...)\`` with no wrapper subheading. Prose paragraphs under `# <name>` and `### \`fn(...)\``, plus `- Param \`name\`: ...` bullets, are captured into the canonical `Spec` AST to generate static HTML API documentation (`terrane doc`) and `///` doc comments in exported `.wit` worlds (`terrane wit`). Optional `## Guidance` blocks (on either `_plate.trn.v.md` or individual module specs) hold pit-of-success agent & implementation steering (preferred entrypoints, `arena_scope` lifetime rules, anti-patterns): they render collapsed inside `<details class="guidance-box">` in `terrane doc` and are returned verbatim by MCP `terrane_std_catalog` so AI agents discover library idioms right inside the compiler oracle.
- **Spec-driven visibility (no `pub`/`priv` keywords in `.trn`):** Functions listed under `## Behavior` in `<module>.trn.v.md` are the module's **public API** (exported in `.wasm` when compiled against a spec, callable across Plates, emitted to `.wit`, and documented by `terrane doc`). All other `(fn ...)` definitions in `<module>.trn` are **private module helpers**—still Z3-proved and capability-checked, but encapsulated so agents can freely refactor internals without breaking downstream Plates.
- **Canonical capabilities & Plate inheritance:** `Only: \`pure\``, or any comma-separated combination of canonical VerifiedMark capabilities (`alloc`, `io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`, `proc`, `dom`, `smt`, `wasm`)—automatically allowing listed capabilities and denying everything else. Leaf specs inside a Plate automatically inherit `## Permissions` and `## Limits` from their ancestor `_plate.trn.v.md` manifests; declare them on a leaf only when tightening below the Plate ceiling.
- **Canonical types:** `int` (`i64`), `i32`, `i64`, `f64`, `bool`, `string`/`bytes`, `buf`, `unit`, plus module-defined `struct`, `enum`, and capability-typed `fn_type` closure types (including cross-plate qualified names such as `ext/http/middleware::HttpHandler`).
- **BDD contracts (`Given` / `When ..., returns ...` / `Returns`), spec-strength gates & struct `## Invariants`:** Preconditions use `- Given \`...\``; unconditional postconditions use `- Returns \`...\`` (shorthand `- Then \`>= 0\`` → `result >= 0`); conditional postconditions use `- When \`cond\`, then \`post\`` (desugaring to `(cond) implies (post)`). Every `## Behavior` export must carry at least one formal contract, executable example/case/fuzz/scenario/diagram, or explicit `- Unchecked: \`<reason>\`` justification (no silent prose), concrete-only `bool` exports must cover both `true` and `false` outcomes, and Stage 10 `vacuity` rejects exports whose spec still passes a trivial constant return stub (`true`/`false`/`0`/`""`). Module-level `## Invariants` (`- \`StructName\`: \`0 <= count <= len(data)\``) are automatically assumed on every input parameter of that struct type and Z3-proved on matching return values and `mut` parameters. Expressions support plain-English `and`, `or`, `not`, `implies`, `x between lo and hi`, `state is Variant` / `state is not Variant`, chained comparisons (`0 <= a <= max`), struct field access (`v.count`, `len(v.data)`), slice quantifiers (`forall(i, 0, len(result), load(result, i) == 0)`, `exists(i, 0, len(xs), load(xs, i) == target)`, `count(i, 0, len(xs), load(xs, i) > 0)`), and multiset equivalence (`permutation(xs, old(xs))`).
- **Optional named resource profiles (`Profile:`) & structural complexity ceilings:** Instead of specifying raw byte/fuel limits on every leaf spec, declare ``- Profile: `embedded` `` (`4 KB` Wasm / `4 KB` memory / `10,000` fuel / `checked` overflow), ``- Profile: `standard` `` (`64 KB` / `1 MB` / `1,000,000` / `checked`), or ``- Profile: `heavy` `` (`128 KB` / `16 MB` / `50,000,000` / `checked`) once in `_plate.trn.v.md` (with any explicit `Wasm size:`, `Memory:`, `Fuel:`, or `Overflow: checked | bv | unbounded` overriding that individual field). Terrane also enforces monotonic structural complexity defaults (`- Max fn params: <= 8`, `- Max fn branches: <= 30`, `- Max loop depth: <= 3`, `- Max fn lines: <= 150`, `- Max file lines: <= 600`) via `compiler/ir_checker` (`E0401`–`E0405`); a child spec can tighten them, and only an ancestor `_plate.trn.v.md` can ratchet a legacy ceiling above defaults.
- **Inline example tables & uniform `#### Fuzz` sweeps:** Standard Markdown tables sit directly under `### \`fn(...)\``, and `#### Fuzz (N runs, ...)` combines uniform generators (`\`n\`: int(0..=1024)`, `\`s\`: bytes(0..=64)`, `\`s\`: ascii(0..=32)`, `\`xs\`: buf(0..=16, -50..=50)`) with single-backtick relational or boolean rules (`- \`decrypt(encrypt(s, k), k) == s\``, `- \`is_non_neg(n)\``).

### VerifiedMark Contracts (Z3 / SMT-LIB2) vs. CEL — When to Use Which

Terrane intentionally separates **compile-time mathematical proofs** from **runtime expression evaluation**. You never write raw SMT-LIB2 directly—`smt_vcgen` compiles your `.trn.v.md` contracts to SMT-LIB2 for Z3 during `terrane verify` / `terrane prove`, and Z3 is never linked into production binaries:

| Dimension | VerifiedMark Contracts → **SMT-LIB2 / Z3** | **CEL** (`std/cel` / `ext/cel`) |
| :--- | :--- | :--- |
| **When it runs** | **Compile / verify time only** (`terrane verify` / `terrane prove`). | **Runtime** inside your compiled binary (microseconds, `Only: alloc`, bounded steps, guaranteed termination). |
| **Question answered** | *"Does this property hold for **all** possible inputs?"* (universal `∀ x`, 64-bit overflow freedom, bounds, `old(x)`, `forall`/`exists`, FSM invariants, counterexample synthesis). | *"Does this **concrete** HTTP request, JSON event, or DB row match this rule right now?"* |
| **Syntax & role** | Plain-English audit predicates (`0 <= a <= max`, `and`, `or`, `implies`, `between`, `is Variant`) in `.trn.v.md`. | Industry-standard C-style expressions (`user.role == 'admin' && amount <= 1000`) for dynamic config, HTTP auth policies, hot-swappable rules, and query filters. |
| **External pushdown** | None (proof-time only). | Compiles safely into parameterized SQL `WHERE` (`ext/cel/sql`), Mongo BSON, Qdrant, Elasticsearch, ClickHouse, Cassandra, DynamoDB, NATS, and AMQP. |

**Rule of thumb:** put **hard, invariant safety guardrails** (money conservation, sanctions/blocklist dominance, state-machine legality, bounds/overflow safety) in `.trn.v.md` contracts proved by Z3, and use **`ext/cel`** (see [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]]) for **runtime-configurable rules, HTTP authorization predicates, and datastore/broker filter pushdown** operating inside that Z3-proved envelope.

### Generating Static HTML API Docs (`terrane doc`)

Run `terrane doc` on any specs directory to emit a self-contained, searchable static HTML documentation site (including Plate indexes, effective `_plate.trn.v.md` ceilings, capability/budget badges, function signatures, prose docs, parameter tables, Z3 contracts, examples, and live Mermaid diagrams):

```bash
terrane doc -o ./api-docs
```

Every `.trn.v.md` spec also exports documented WebAssembly Interface Types (`/// ...` comments) via:

```bash
terrane wit examples/snippets/arena_sum.trn.v.md
```

### Rich Typed Example Tables

Inline Markdown example tables directly under `### \`fn(...)\`` support quote- and escape-aware cells across every Terrane value type, plus optional `seed` and `stdout` columns for deterministic side-effectful functions:

| Type | Cell Syntax | Examples |
| :--- | :--- | :--- |
| `int` / `i32` / `i64` | Decimal or `0x`/`-0x` hex (with `_`/`,` separators) | `42`, `-10`, `0xFFFF_FFFF` |
| `bool` | Boolean literal | `true`, `false` |
| `bytes` | UTF-8 string (`"..."` or `'...'` single-quoted with unescaped `"`) or raw bytes (`b"..."`) with `\n`, `\r`, `\t`, `\0`, `\"`, `\'`, `\|`, `\xNN` | `"Hello!\n"`, `'{"id":"ord-1"}'`, `b"\xFF\xFE"` |
| `buf` | Bracketed `i64` array | `[]`, `[10, 20, 0x0A]` |
| `enum` (unit or payload) | Variant name or `Variant(args...)` | `Pending`, `Applied(Authorized)`, `Ok(7)`, `Err(2)` |
| `struct` | Named or anonymous record | `Point { x: 1, y: 2 }`, `{ x: 0, y: 0 }` |
| `unit` | Unit literal | `unit` |
| Special columns | Optional `seed` (virtual RNG/clock seed) and `stdout` (exact UTF-8 output) | `\| times \| returns \| stdout \|` |

```markdown
## Behavior

### `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- When `tag(state) >= 3`, returns `result is Rejected`

| state | event | returns |
| --- | --- | --- |
| Pending | Authorize | Applied(Authorized) |
| Shipped | Cancel | Rejected(1) |
```

### Spec `## Constants`, Multi-Line `#### Case` Blocks & `@file(...)` Fixtures

Specs can declare shared constants in `## Constants` (reused in `Given`/`When`/`Returns` contracts, `#### Fuzz` ranges, inline example tables, and `#### Case` blocks), plus named multi-line `#### Case` blocks with fenced code payloads and safe relative `@file("path")` fixtures (absolute paths and `..` traversal are rejected):

````markdown
## Constants
- `MAX_TIMES = 10`
- `GREETING = "Hello, Terrane!\n"`

## Behavior

### `shift_ascii(src: bytes, shift: int) -> bytes`
#### Case: multiline ROT13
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

#### Case: external fixture
- `shift`: `0`
- `src`: `@file("examples/.trn/hello_world.trn")`
- `returns`: `@file("examples/.trn/hello_world.trn")`
````

---

## Executable Mermaid State Machines (`#### State Machine`)

Any exported `(state: StateEnum, event: EventEnum)` transition function can include a `#### State Machine` subsection containing a standard GitHub-rendered ```` ```mermaid ```` `stateDiagram-v2` block:

````markdown
## Behavior

### `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- When `tag(state) >= 3`, returns `result is Rejected`

#### State Machine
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

## Executable Mermaid Sequences (`## Sequence` / `#### Sequence`) & Topologies (`## Topology`)

In addition to `stateDiagram-v2` FSMs, `.trn.v.md` executes two more GitHub-rendered Mermaid diagram types:

### Multi-Step Interaction Traces (`sequenceDiagram`)
Use top-level `## Sequence: <label>` (calling across multiple exports) or function-level `#### Sequence: <label>` with optional `- Seed: <N>`:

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

## Multi-Seed Chaos Simulation (`#### Simulate`)

For side-effectful or distributed systems built on `std/sim/world` or `std/rand/prng`, add a `#### Simulate` subsection under any exported function to sweep sequential deterministic seeds and assert invariants across every schedule:

```markdown
## Behavior

### `run_retry_broker(jobs: int, drop_pct: int, dup_pct: int, fail503_pct: int) -> int`

#### Simulate (50 seeds, seed_start: 1000)
- `run_retry_broker(10, 0, 60, 0) == 10`
- `run_retry_broker(8, 25, 40, 20) == 8`
- `run_retry_broker(8, 50, 50, 40) >= 0`
```

- Runs `N` sequential seeds (`seed_start .. seed_start + N`, default `seed_start = 1`, `1 <= N <= 10,000`).
- Supports optional `- Given ...` virtual host pre-state bullets (`db`, `fs`, `http`, `clock`) placed before the property bullets and applied fresh before every seed (`Given seed = ...` is rejected inside `#### Simulate` because the header governs the seed sweep).
- Automatically runs the first seed twice and asserts bit-identical `(return_val, stdout, fuel_consumed, arena_bytes_used)` replay determinism.
- Supports `==`, `!=`, `<`, `<=`, `>`, and `>=` invariant checks (with full typed arguments and `## Constants`), enforcing `max_fuel` and `max_arena_bytes` on every seed.
- On failure, returns `stage: "simulate"` with `witness: { "kind": "simulate", "seed": <failing_seed> }` in `verifiedmark-report/0.5` JSON for instant 1-seed replay (`terrane run --seed <failing_seed>`).

## Stateful Host Scenarios (`#### Scenario:`)

For capability-confined modules interacting with deterministic `SimDb`, `SimFs`, or `SimHttp`, add `#### Scenario: <label>` subsections under any exported function to seed virtual host state, invoke the export, and assert both return values and post-execution host state:

```markdown
### `pay_order(id: bytes) -> bytes`

#### Scenario: full create, pay, double-pay conflict, and delete lifecycle
- Given `db["order:ord-1"] is absent`
- When `create_order('{"id":"ord-1","cents":2500}')`
- Then `status == 201`
- When `pay_order("ord-1")`
- Then `status == 200`
- Then `returns contains '"paid":true'`
- Then `db["order:ord-1"] == '{"id":"ord-1","cents":2500,"paid":true}'`
- When `pay_order("ord-1")`
- Then `status == 409`
```

Supported clauses (per [VerifiedMark Core `verifiedmark-core/0.5`](https://github.com/bradwestness/verifiedmark/blob/main/SPEC.md) + [WebAssembly Profile](https://github.com/bradwestness/verifiedmark/blob/main/profiles/wasm.md)):
- **Setup (`- Given ...`):** `db["k"] = "bytes"`, `db["k"] is absent`, `fs["path"] = "bytes"`, `fs["path"] is absent`, `http METHOD "url" -> <status> "body"`, `http METHOD "url" -> timeout` (deterministic `504` timeout response), `clock = "<rfc3339-utc>"` (pins the virtual clock to a fixed UTC timestamp in ms), `seed = N`.
- **Invocation (`- When ...`):** `<fn>(args...)` or `advance_clock(<N><ms|s|m|h>)` (one or more sequential steps per scenario, sharing a single persistent `SimDb`/`SimFs`/`SimHttp`/virtual-clock state and invoking any export of the module).
- **Assertions (`- Then ...`):** `returns == <val>`, `returns contains "bytes"`, `status == <u16>` (HTTP response envelope shorthand), `stdout == "text"`, `stdout contains "text"`, `db["k"] == "bytes"`, `db["k"] is absent`, `fs["path"] == "bytes"`, `fs["path"] is absent`, `http METHOD "url" was called`, `http METHOD "url" was called with "body"`, `http METHOD "url" was not called`.
- **Single-quoted strings (`'...'`):** UTF-8 literals where `"` requires no escaping, keeping inline JSON and HTML payloads readable.

## Spec-Only Interfaces (`## Interface`) & Compile-Time DI (`## Bindings`)

High-level Plates can depend on **contract-only `## Interface` specs** (no `.trn` implementation file allowed) and bind concrete implementations at compile time via `## Bindings` in `_plate.trn.v.md` (or a leaf/test spec override):

```markdown
# payments/gateway
## Permissions
- Only: `alloc`
## Interface
### `charge_order(order_id: bytes, cents: int) -> bool`
- Given `len(order_id) <= 64`
- Returns `(len(order_id) == 0 or cents <= 0) => (result == false)`
```

```markdown
# orders_api
## Permissions
- Only: `alloc, db`
## Bindings
- `payments/gateway` = `payments/stub_gateway`
```

Before linking, Terrane proves **behavioral subtyping** for every bound implementation:
1. **Capability confinement:** Declared and transitive module effects must stay within the interface's `## Permissions` ceiling.
2. **Exact signatures:** Every interface export must exist with matching parameter names, parameter types, and return type.
3. **Z3 contract refinement:** Z3 proves the concrete implementation satisfies all interface `Given`/`Returns` contracts.
4. **Zero-overhead substitution:** Verified bindings are substituted directly at link time with zero runtime indirection, and any unbound interface fails closed at stage `dependencies`.

## Verification Gates (`terrane verify`)

1. **Static Check (`check`):** Verifies types, ownership modes, effects, and ensures zero unresolved typed holes remain.
2. **Capability Boundary (`capabilities`):** Every function in the module must obey both `allow` and `deny` rules.
3. **Export Signatures & Anti-Cheat Contract Overlay (`exports` + `proof`):**
   - Verifies every exported function matches arity, parameter types, and return type (forbidding reserved parameter name `result` to prevent variable-capture bypasses).
   - Overlays the spec's authoritative `requires`/`ensures` onto the module before running **Z3**—preventing an agent from cheating by weakening its own postconditions or strengthening preconditions.
4. **Wasm Size Budget (`budget`):** Emits and validates `.wasm`, enforcing `max_wasm_bytes`.
5. **Deterministic Scenarios, Seeded Properties & Resource Budgets (`scenario` + `budget`):**
   - Executes every example and seeded property (always including range endpoints) natively and checks declared resource budgets.
6. **Canonical Machine-Readable Report (`terrane verify --json`):**
   - Emits JSON conforming to the canonical [`verifiedmark-report/0.5`](https://github.com/bradwestness/verifiedmark/blob/main/schemas/verify-report.v0.5.schema.json) schema (`schema_version`, `profile: "verifiedmark-wasm/0.5"`, `tool`, `passed`, `stage`, `message`, `summary`, `diagnostics`, `digests`, `evidence`, optional `reports`, and Terrane telemetry in `extensions`; witnesses live strictly on `diagnostics[].witness`).

## Namespaces & Directory Policies (`_plate.trn.v.md`)

Large repositories can organize specs into nested directories using slash-separated namespaces (`# compiler/sexpr_lexer`) and drop an optional `_plate.trn.v.md` into any directory to declare **monotonic capability and budget ceilings**:

```markdown
# compiler

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 128 KB
- Fuel: <= 10,000
```

When you run `terrane verify <plates-dir>` (for example, `terrane verify plates/compiler`, or simply `terrane verify` for the whole `plates/` tree or a single-Plate root repo), Terrane resolves each spec's local `.trn/<name>.trn` implementation automatically, composes every ancestor `_plate.trn.v.md` outermost-first, rejects any child policy or spec that attempts to widen capabilities or budgets, and verifies each spec against its matching `.trn` module.

## App Packaging Metadata (`## App`)

Any Plate `_plate.trn.v.md` can declare an optional **`## App`** section (a Terrane packaging extension ignored by the core Z3/Wasm verifier) to configure `terrane bundle` and `terrane install` across Linux, macOS, Windows, Android, and iOS—whether the app uses Pave WebView or a third-party native widget/GPU shell (Compose, SwiftUI, Metal, Vulkan, SDL):

```markdown
## App
- Id: `cc.westness.mobile-notes`
- Name: `Pave Mobile Notes`
- Icon: `assets/icon.png`
- TrayIcon: `assets/tray-symbolic.svg`
- Mode: `window`
- Theme: `system`
- Window: `960x640`
- Categories: `Utility;`
- SingleInstance: `true`
- Args: `--desktop`
- Device: `haptics, camera, sensors, location`
- AndroidShell: `android`
- IosShell: `ios`
```

- **Framework-agnostic mobile shell overlays (`- AndroidShell:` / `- IosShell:`):** By default, `terrane bundle --target android-arm64` and `--target ios-arm64` generate the built-in Pave WebView Gradle / Xcode shells (looking for optional file overrides under `<plate>/android/` and `<plate>/ios/`). Third-party frameworks or native widget repositories can point `- AndroidShell:` / `- IosShell:` to their own shell directory to replace `MainActivity.kt`, `AndroidManifest.xml`, `build.gradle.kts`, `PaveMobileViewController.swift`, `PaveSysBridge.c`, `Info.plist`, or `project.pbxproj` while still reusing Terrane's cross-target native binary/archive emitter, dual-slice `XCFramework` packaging, least-privilege `Device:` permissions, and `terrane bundle` CLI with zero compiler changes.

## Exporting `.wit`

Run `terrane wit <spec.trn.v.md>` to emit a standard WebAssembly Component Model `.wit` world. Hierarchical namespaces like `compiler/sexpr_lexer` map directly to `package compiler:sexpr-lexer@0.1.0;`.
