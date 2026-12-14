# Language IR & Semantic Graph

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
| `i32` | Signed 32-bit integer | Explicit literals via `(i32 42)` |
| `i64` | Signed 64-bit integer | Default integer literal |
| `f64` | IEEE-754 64-bit float | Decimal literals (`1.5`) |
| `bool` | Boolean (`true`/`false`) | Lowered to Wasm `i32` (`0`/`1`) |
| `unit` | Empty value (`unit`) | Zero Wasm return values |
| `buf` | Linear-memory `i64` buffer handle | Packed `(ptr: u32 << 32) \| (len: u32)`; owned resource |
| `bytes` | Linear-memory byte buffer handle | Packed `(ptr: u32 << 32) \| (len: u32)`; `alloc_bytes`, `load_u8`, `store_u8`, `copy_bytes`, `len`, string literals (`"..."`) |
| `StructName` | Fixed-layout struct handle | `PascalCase` name declared via `(struct Name (field f ty) ...)`; 8-byte aligned slots, `(new ...)`, `(get ...)`, `(set_field ...)`; owned resource |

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

Linear-memory arenas start at **16 pages (1 MiB)** and automatically grow via Wasm **`memory.grow`** up to **1024 pages (64 MiB)** inside `alloc`, `alloc_bytes`, and `new`, trapping deterministically (`unreachable`) if the host rejects growth.

## Operators & Control Flow

- **Arithmetic & Comparison:** `add`, `sub`, `mul`, `div`, `rem`, `neg`, `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `and`, `or`, `not`, `implies`, `select`.
- **Bitwise & Shifts (integers):** `band`, `bor`, `bxor`, `shl`, `shr` (arithmetic), `shr_u` (logical). Verified in Z3 via 64-bit bit-vectors (`int2bv`/`bv2int`).
- **Structured Loops:** `(while (inv <pred>) <cond> <stmts>...)` with `(break)` and `(continue)` (verified against enclosing loop invariants; rejected outside loops with `E0110`).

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
| `alloc` | `(alloc <count>) -> buf`, `(alloc_bytes <count>) -> bytes`, `(new <Struct> ...) -> Struct` |

Effects propagate transitively across calls (`E0301`). Contracts (`req`, `ens`, `inv`, `assert`) must be strictly pure (`E0302`).

## Typed Holes

Agents can leave `(hole ?name)` (or `?name`) inside incomplete functions. `terrane check --json` reports the exact expected type, active capabilities, and every live non-moved binding in scope.

## Content-Addressed BLAKE3 Graph

`terrane-ir` formats each function canonically (stripping comments and formatting differences) and hashes it with **BLAKE3**. `GraphStore` tracks active `name -> hash` bindings, historical hashes, call-graph edges, and transitive reverse dependents invalidated by any atomic function patch.
