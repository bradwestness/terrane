# Language IR & Semantic Graph

> Looking for the full syntax, grammar, host operations, ABI, and diagnostic code reference? See the [[Terrane Language Reference|Language-Reference]].

Terrane's agent-facing IR uses a canonical prefix S-expression SSA/ANF wire format with zero operator-precedence ambiguity and zero whitespace sensitivity.

## Module & Function Structure

```lisp
(module ring_math
  (fn clamp_add
    (params (val a i64) (val b i64) (val max i64))
    (eff)
    (req (and (ge a 0) (ge b 0) (gt max 0) (le a max) (le b max)))
    (ens (and (ge result 0) (le result max)))
    (ret i64)
    (body
      (let sum (add a b))
      (if (gt sum max)
        (then (ret max))
        (else (ret sum))))))
```

## Types

| Type | Representation | Notes |
| :--- | :--- | :--- |
| `i32` | Signed 32-bit integer | Explicit literals via `(i32 42)` or `(i32 0x2A)` |
| `i64` | Signed 64-bit integer | Decimal (`1_000_000`) or hex (`0xFFFF_FFFF`, `-0x10`) literals |
| `f64` | IEEE-754 64-bit float | Decimal literals (`1.5`) |
| `bool` | Boolean (`true`/`false`) | Lowered to Wasm `i32` (`0`/`1`) |
| `unit` | Empty value (`unit`) | Zero Wasm return values |
| `buf` | Linear-memory `i64` buffer handle | Packed `(ptr: u32 << 32) \| (len: u32)`; owned resource |
| `bytes` | Linear-memory byte buffer handle | Packed `(ptr: u32 << 32) \| (len: u32)`; `alloc_bytes`, `load_u8`, `store_u8`, `copy_bytes`, `len`, string literals (`"..."`) |
| `StructName` | Fixed-layout struct handle | `PascalCase` name declared via `(struct Name (field f ty) ...)`; 8-byte aligned slots, `(new ...)`, `(get ...)`, `(set_field ...)`; owned resource |

## Module Constants (`const`) & Hex Literals

Modules can declare zero-overhead compile-time scalar constants at top level alongside `struct`, `enum`, and `fn`:

```lisp
(module compiler/wasm_emit
  (const MOD_INFO_WORDS i64 2048)
  (const MASK_U32       i64 0xFFFF_FFFF)
  (const FLAG_STRICT    bool true)
  (const GREETING       bytes "Hello, Terrane!\n")
  ...)
```

- Supported types: `i64`, `i32`, `f64`, `bool`, and `bytes` (decimal or `0x`/`0X` hex integer literals with optional `_` separators, or UTF-8 string literals).
- Scalar constants inline directly into Wasm constant instructions (`i64.const`/`i32.const`) and Z3 SMT literals with **zero runtime/Wasm overhead**; `bytes` constants lower to deduplicated static WebAssembly Section 11 Data slices with read-only ownership (`E0202` if passed as `mut`/`mv`) and static Z3 length tracking (`(len GREETING) == 16`). All constants work inside `(req ...)` / `(ens ...)` / `(inv ...)` contracts and inline cleanly across linked Plates without name collisions.
- Duplicate constants or collisions with struct/enum names fail with `E0120`; mutating a constant via `(set ...)` fails with `E0203`; parameters and `let` bindings shadow constants lexically.

## Structs, Bulk Memory Copy & Growable Arenas

```lisp
(struct Point (field x i64) (field y i64))
(struct Rect (field origin Point) (field width i64) (field height i64))

; Allocate & mutate fixed-layout structs (requires `alloc` for `new`; `mut`/`mv` for `set_field`)
(let r (new Rect (new Point x y) w h))
(let p (get r origin))
(set_field p x (add (get p x) dx))

; Bulk Wasm 2.0 `memory.copy` — Z3 proves count >= 0 and both src/dst ranges in bounds!
(copy_bytes out 0 a 0 (len a))
```

Linear-memory arenas start at **16 pages (1 MiB)** and automatically grow via Wasm **`memory.grow`** up to **1024 pages (64 MiB)** inside `alloc`, `alloc_bytes`, `new`, and payload `make`, trapping deterministically (`unreachable`) if the host rejects growth.

## Tagged Enums & Exhaustive `match`

Modules can declare fixed-layout discriminated unions with `(enum Name (variant V0 ty...) ...)`:

- **Unit-only enums** (all variants carry 0 payload fields, e.g., `(enum OrderState (variant Pending) (variant Paid))`) lower directly to zero-allocation `i64` discriminants (`0, 1, 2, ...`), are copyable `val` scalars, require zero `alloc` capability, and can appear in pure contracts.
- **Payload-carrying enums** (e.g., `(enum ResultI64 (variant Ok i64) (variant Err i64))`) lower to fixed-layout linear-memory records `[tag, payload_0, ...]` (8-byte aligned slots, `(ptr << 32) | slot_count`), require `(eff alloc)` on `(make ...)`, and obey resource ownership (`mv`/`ref`/`mut`).
- **Expressions:** `(make Enum Variant args...)` constructs a variant; `(is expr Variant)` tests the discriminant (`bool`, valid in contracts); `(tag expr)` extracts the 0-based `i64` discriminant.
- **Exhaustive `match`:** `(match scrutinee (case (Variant b0 ...) stmts...) (case _ stmts...))` enforces compile-time exhaustiveness (`E0111`), rejects duplicate variant arms (`E0112`), rejects unreachable arms after `_` (`E0113`) and redundant wildcards (`E0114`), propagates read-only borrows from `ref` scrutinees, and narrows variant tags & payloads inside Z3 SMT proofs.

## Operators & Control Flow

- **Arithmetic & Comparison:** `add`, `sub`, `mul`, `div`, `rem`, `neg`, `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `and`, `or`, `not`, `implies`, `select`.
- **Bitwise & Shifts (integers):** `band`, `bor`, `bxor`, `shl`, `shr` (arithmetic), `shr_u` (logical). Verified in Z3 via 64-bit bit-vectors (`int2bv`/`bv2int`).
- **Branching:** `(if <cond> (then <stmts>...) [(elif <cond> <stmts>...) ...] [(else <stmts>...)])` with short-circuiting branch assumptions and phi-variable merges in Z3 (`smt_vcgen`), branch-isolated move tracking (`ir_checker`), and structured Wasm `if`/`else` lowering (`wasm_emit`).
- **Structured Loops & Termination:** `(while (inv <pred>) [(decreases <expr>)] <cond> <stmts>...)` with `(break)` and `(continue)` (verified against enclosing loop invariants; optional `(decreases <expr>)` proves total loop termination in Z3; rejected outside loops with `E0110`).
- **Contract-Only Quantifiers:** `(forall <var> <lo> <hi> <body>)` inside `(req ...)`, `(ens ...)`, `(inv ...)`, and `(assert ...)` enables SMT Array-theory proofs over `buf` and `bytes` element contents.
- **Structured Concurrency (`(eff async)`):**
  - `(scope <stmts>...)`: lexically scoped concurrency region (no detached tasks; inner `let` bindings stay scoped).
  - `(join (let a <expr_a>) (let b <expr_b>))`: concurrent fork-join with static data-race freedom (`E0204` forbids concurrent `mut`/`mv` aliasing across branches). Virtual time advances by `max(dt_a, dt_b)` with seeded branch-order fuzzing.
  - `(race <expr_a> <expr_b>)`: concurrent race requiring identical branch types `T`, static data-race freedom (`E0204`), sound Z3 verification over both outcomes, and deterministic cancellation of the slower branch (`min(dt_a, dt_b)`, discarding loser `io`/`stdout`).
  - `(host async.sleep_ms <i64>) -> unit` (Z3 proves `ms >= 0`) and `(host async.yield) -> unit`.

## Ownership & Borrowing Modes

Every parameter declares its mode explicitly:

- `val` — Copyable scalar value (rejected on resources like `buf`, `E0200`).
- `mv` — Owned move. Passing a `buf` to a `mv` parameter consumes it; subsequent reads fail with `E0201`.
- `mut` — Exclusive mutable borrow. Required to `(store buf idx val)` or reassign via `(set ...)`. Cannot be aliased with another argument in the same call (`E0204`).
- `ref` — Shared immutable borrow. Allows `(load ...)` and `(len ...)`, rejects `(store ...)` (`E0202`).

## Explicit Capability Effects

Every function declares `(eff ...)`:

| Effect | Operations Gated |
| :--- | :--- |
| `io` | `(host io.write_i64 <i64>)`, `(host io.write_bytes <bytes>)` |
| `clock` | `(host clock.now) -> i64` |
| `rng` | `(host rng.next_i64) -> i64` |
| `alloc` | `(alloc <count>) -> buf`, `(alloc_bytes <count>) -> bytes`, `(new <Struct> ...) -> Struct`, payload `(make <Enum> <Variant> ...) -> Enum` |
| `async` | `(scope ...)`, `(join ...)`, `(race ...)`, `(host async.sleep_ms <i64>)`, `(host async.yield)`, `(host chan.new/send/recv/close/len/is_closed ...)` |
| `fs` | Virtualized path-confined filesystem (`fs.exists`, `fs.read_bytes`, `fs.write_bytes`, `fs.delete`, `fs.list`) |
| `http` | Virtualized host-allowlisted HTTP client (`http.get`, `http.post`, `http.last_status`) |
| `db` | Virtualized prefix-confined KV/table store (`db.has`, `db.get`, `db.put`, `db.delete`) |
| `net` | Virtualized address-confined TCP/UDP sockets (`net.connect`, `net.send`, `net.recv`, `net.close`) |

Effects propagate transitively across calls (`E0301`). Contracts (`req`, `ens`, `inv`, `assert`) must be strictly pure (`E0302`).

## Typed Holes

Agents can leave `(hole ?name)` (or `?name`) inside incomplete functions. `terrane check --json` reports the exact expected type, active capabilities, and every live non-moved binding in scope.

## Content-Addressed BLAKE3 Graph

`terrane graph` formats each function canonically (stripping comments and formatting differences) and hashes it with **BLAKE3**. The semantic graph tracks active `name -> hash` bindings, historical hashes, call-graph edges, and transitive reverse dependents invalidated by any atomic function patch—driving both `terrane mcp` incremental edits and the `.terrane/cache/` `.trno` / proof caches.
