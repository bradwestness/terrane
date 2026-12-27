# Terrane Language Reference

Complete reference for the **Terrane** programming language (`.trn`), covering lexical syntax, module structure, types, ownership & borrowing, expressions, statements, control flow, memory & arena scopes, capability effects, host operations, formal verification contracts, compilation targets, and compiler diagnostic codes.

> In everyday Terrane workflows, humans author readable [[VerifiedMark specifications (`.trn.v.md`)|Spec-Format]] while AI coding agents write `.trn` implementations under each Plate's hidden `.trn/` folder. This page is the authoritative reference for the `.trn` language itself.

---

## 1. Lexical Structure

Terrane uses a canonical prefix S-expression SSA/ANF grammar with zero operator-precedence ambiguity and zero indentation sensitivity.

- **Comments:** `;` starts a line comment extending to `\n`.
- **Whitespace:** spaces, tabs (`\t`), `\r`, and `\n` separate tokens.
- **Identifiers:** `[A-Za-z_][A-Za-z0-9_/:.-]*`
  - Module namespaces use `/` segments (e.g., `std/core/fmt`, `tools/common/trno`).
  - Cross-module symbols use `::` (e.g., `std/alloc/str_buf::str_buf_new` or `sb::str_buf_new` via `use`).
  - Struct and enum names are `PascalCase` (e.g., `Point`, `StrBuf`, `OrderState`).
  - Typed holes begin with `?` (e.g., `(hole ?body)` or `?todo`).
- **Integer Literals:**
  - Decimal (`0`, `42`, `-7`, `1_000_000`) and hexadecimal (`0xFF`, `0xFFFF_FFFF`, `-0x10`) with optional `_` visual separators.
  - Default integer type is `i64`; explicit 32-bit integers use `(i32 42)` or `(i32 0x2A)`.
- **Floating-Point Literals:** IEEE-754 `f64` decimals (`0.0`, `3.14159`, `-1.5`).
- **Boolean & Unit Literals:** `true`, `false`, `unit`.
- **Byte / String Literals:** Double-quoted UTF-8 byte slices (`"hello\n"`). Supported escapes: `\n`, `\r`, `\t`, `\\`, `\"`, `\0`, and `\xHH` (exact raw byte). String literals lower to deduplicated read-only static data slices with statically tracked `(len ...)`.

---

## 2. Module & Multi-File Layout

Every `.trn` file contains a single `(module <namespace> ...)` form:

```lisp
(module math/ring
  (use std/core/cursor as cur)

  (const MAX_RING i64 0x1000)

  (struct Counter
    (field value i64)
    (field limit i64))

  (enum Status
    (variant Ready)
    (variant Full i64))

  (fn bump
    (params (mut c Counter) (val delta i64))
    (eff)
    (req (and (ge delta 0) (le delta (sub (get c limit) (get c value)))))
    (ens (eq (get c value) (add (old (get c value)) delta)))
    (ret unit)
    (body
      (set_field c value (add (get c value) delta))
      (ret unit))))
```

### Top-Level Items

| Form | Purpose |
| :--- | :--- |
| `(use <module_ns> as <alias>)` | Shortens qualified calls (`alias::fn_name`), types (`alias::Type`), and constants (`alias::CONST`) within the module. |
| `(const <NAME> <ty> <lit>)` | Compile-time constant (`i64`, `i32`, `f64`, `bool`, or `bytes`). Inlines into machine code and Z3 SMT with zero runtime cost. |
| `(struct <Name> (field <f> <ty>) ...)` | Fixed-layout heap record (8-byte aligned slots, linear-memory handle). |
| `(enum <Name> (variant <V> [<ty>...]) ...)` | Discriminated union (zero-alloc `i64` scalar when all variants carry 0 fields; heap record otherwise). |
| `(fn <name> (params ...) (eff ...) [(req ...)] [(ens ...)] (ret <ty>) (body ...))` | Function definition with explicit ownership modes, capability effects, and optional Z3 contracts. |

### Multi-File Private Parts & Intra-Plate Siblings

- **Multi-file modules:** Large modules can be split across ordered private part files inside `<plate>/.trn/<stem>/` (e.g., `00_catalog.trn`, `10_link.trn`), each declaring the same `(module <ns> ...)`. The compiler merges parts in lexicographical filename order automatically while enforcing per-file complexity ceilings (`Max file lines`).
- **Intra-plate sibling modules:** Calling another module in the same Plate (`<plate>/<sibling>::fn`) resolves automatically without declaring a self-referential `## Dependencies` entry in `.trn.v.md`.

---

## 3. Type System & Memory Representation

Terrane has **zero implicit coercions**, **zero null pointers**, and **zero garbage collection**.

| Type | Kind | ABI / Representation | Copyable (`val`)? |
| :--- | :--- | :--- | :--- |
| `i32` | Scalar | Signed 32-bit integer | Yes |
| `i64` | Scalar | Signed 64-bit integer | Yes |
| `f64` | Scalar | IEEE-754 64-bit float | Yes |
| `bool` | Scalar | `0` (`false`) or `1` (`true`) | Yes |
| `unit` | Scalar | Zero-sized empty value | Yes |
| Unit `Enum` | Scalar | 0-based `i64` discriminant (`0, 1, 2, ...`) | Yes |
| `buf` | Resource | Packed 64-bit handle `(ptr: u32 << 32) \| (len: u32)` pointing to `len` `i64` words | No (`mv`/`ref`/`mut`) |
| `bytes` | Resource | Packed 64-bit handle `(ptr: u32 << 32) \| (len: u32)` pointing to `len` `u8` bytes | No (`mv`/`ref`/`mut`) |
| `Struct` | Resource | Packed 64-bit handle `(ptr: u32 << 32) \| (field_count: u32)`; 8-byte aligned slots | No (`mv`/`ref`/`mut`) |
| Payload `Enum` | Resource | Packed 64-bit handle `(ptr: u32 << 32) \| (1 + max_fields)`; slot 0 = `i64` tag, slots `1..` = payload fields | No (`mv`/`ref`/`mut`) |

### Linear-Memory Bump Arena

All heap allocations (`alloc`, `alloc_bytes`, `new`, payload `make`) allocate from a deterministic bump arena (initial 1 MiB, dynamically growing up to 64 MiB via `memory.grow` in Wasm or lazy virtual-memory reservation via `mmap`/`VirtualAlloc` on native targets). Native workers track a per-thread high-water mark so virgin OS-zeroed pages are never eagerly faulted into RSS, while bytes reclaimed and reused via `arena_scope` are deterministically zeroed. Every allocation checks an unsigned 64 MiB count guard before allocating.

---

## 4. Ownership & Borrowing Modes

Every function parameter explicitly declares one of four ownership modes:

| Mode | Meaning | Allowed On | Rules |
| :--- | :--- | :--- | :--- |
| `(val x T)` | Pass-by-value copy | Scalars (`i32`, `i64`, `f64`, `bool`, `unit`, unit enums) | Rejected on resource types. |
| `(mv x T)` | Owned move | Resources (`buf`, `bytes`, structs, payload enums) | Consumes caller binding; subsequent use fails with `E0201`. |
| `(ref x T)` | Shared immutable borrow | Resources | Allows `(load ...)`, `(load_u8 ...)`, `(get ...)`, `(len ...)`, `(subslice_*)`. Mutation rejected (`E0202`). |
| `(mut x T)` | Exclusive mutable borrow | Resources | Allows `(store ...)`, `(store_u8 ...)`, `(set_field ...)`, `(copy_bytes ...)`. Cannot alias another argument in the same call (`E0204`). |

- Local bindings created with `(let x expr)` are immutable (`E0203` on `(set x ...)`).
- Mutable locals require `(let_mut x expr)` and update via `(set x expr)`.
- Passing a mutable struct field `(get ctx field)` directly to a `(mut ...)` parameter is supported with Z3 pre-state framing via `(old (get ctx field))`.

---

## 5. Expressions & Operators

### Arithmetic, Bitwise & Comparisons

| Category | Operators | Notes |
| :--- | :--- | :--- |
| Arithmetic | `(add a b ...)`, `(sub a b)`, `(mul a b)`, `(div a b)`, `(rem a b)`, `(neg a)` | `add` is N-ary (`>= 2` operands, left-associative with per-step overflow checking). Z3 proves `b != 0` on `div`/`rem`; overflow checked per `unbounded` / `checked` / `bv` mode. |
| Floating-Point (`f64`) | `(fadd a b)`, `(fsub a b)`, `(fmul a b)`, `(fdiv a b)`, `(fmin a b)`, `(fmax a b)`, `(fabs a)`, `(fneg a)`, `(fsqrt a)`, `(ffloor a)`, `(fceil a)`, `(ftrunc a)`, `(fnearest a)` | Hardware IEEE-754 binary64 ops across Wasm (`f64.*`), x86-64 SSE2/SSE4.1, ARMv8-A FP, and LLVM IR. |
| Float Comparisons & Casts | `(feq a b)`, `(fne a b)`, `(flt a b)`, `(fle a b)`, `(fgt a b)`, `(fge a b)`, `(i64_to_f64 n)`, `(f64_to_i64 x)`, `(f64_to_bits x)`, `(f64_from_bits bits)` | NaN-safe IEEE-754 comparisons returning `bool`, signed integer conversions, and zero-cost 64-bit bit-pattern reinterpretation. See `std/math/float` and `std/math/decimal`. |
| Bitwise & Shifts | `(band a b)`, `(bor a b ...)`, `(bxor a b)`, `(shl a b)`, `(shr a b)`, `(shr_u a b)` | `bor` is N-ary (`>= 2` operands, left-associative for clean bitfield assembly). `shr` is arithmetic right shift; `shr_u` is logical unsigned right shift. Proved via Z3 64-bit bit-vectors. |
| Comparisons | `(eq a b)`, `(ne a b)`, `(lt a b)`, `(le a b)`, `(gt a b)`, `(ge a b)` | Return `bool`. |
| Logic | `(and a b ...)`, `(or a b ...)`, `(not a)`, `(implies a b)` | Variadic `and`/`or` supported; `implies` is used in contracts. |
| Conditional Value | `(select cond then_val else_val)` | Branchless typed expression returning `then_val` or `else_val` (both arms must have equal type). |

### Buffers, Slices & Structs

| Expression / Statement | Signature & Behavior | Effect |
| :--- | :--- | :--- |
| `(alloc n)` | Allocates zero-initialized `buf` of `n` `i64` words. Z3 proves `n >= 0`. | `alloc` |
| `(alloc_bytes n)` | Allocates zero-initialized `bytes` of `n` bytes. Z3 proves `n >= 0`. | `alloc` |
| `(len b)` | Returns `i64` element count of `buf` or byte length of `bytes` (`>= 0`). | pure |
| `(load b idx)` | Loads `i64` at `b[idx]`. Z3 proves `0 <= idx < len(b)`. | pure |
| `(store b idx val)` | Stores `val: i64` at `b[idx]`. Requires `mut`/`mv`; Z3 proves `0 <= idx < len(b)`. | pure |
| `(load_u8 b idx)` | Loads unsigned byte `0..=255` as `i64` at `b[idx]`. Z3 proves `0 <= idx < len(b)`. | pure |
| `(store_u8 b idx val)` | Stores low 8 bits of `val` at `b[idx]`. Requires `mut`/`mv`; Z3 proves `0 <= idx < len(b)`. | pure |
| `(copy_bytes dst dst_off src src_off count)` | Bulk copies `count` bytes (`memory.copy`). Z3 proves `count >= 0` and both `[off, off+count]` ranges in bounds. | pure |
| `(simd_xor_bytes dst a b n)` | 128-bit bytewise XOR (`v128.xor` / SSE2 `pxor` / NEON `eor.16b` / LLVM `<16 x i8>`). Z3 proves `0 <= n <= len(dst), len(a), len(b)`. | pure |
| `(simd_find_u8 data start n needle)` | 128-bit 16-byte vector scan (`i8x16.eq` + `i8x16.bitmask` + `ctz` / SSE2 `pcmpeqb`+`pmovmskb`+`bsf` / NEON `cmeq`+`umaxv`), returning index or `-1`. Z3 proves `[start, start+n] <= len(data)` and models `-1` or `start <= result < start + n`. | pure |
| `(simd_add_i64 dst a b n)` / `(simd_sub_i64 dst a b n)` | 128-bit 2-lane wrapping `i64` vector add/sub (`i64x2.add`/`sub`, SSE2 `paddq`/`psubq`, NEON `add`/`sub.2d`, LLVM `<2 x i64>`). Z3 proves `0 <= n <= len(dst), len(a), len(b)`. | pure |
| `(simd_sum_i64 a n)` | 128-bit 2-lane wrapping `i64` horizontal sum (`i64x2.add` + `extract_lane`). Z3 proves `0 <= n <= len(a)`. | pure |
| `(simd_add_f64 dst a b n)` / `(simd_mul_f64 dst a b n)` / `(simd_dot_f64 a b n)` | 128-bit 2-lane IEEE-754 `f64` vector add/mul/dot (`f64x2.add`/`mul`, SSE2 `addpd`/`mulpd`, NEON `fadd`/`fmul.2d`, LLVM `<2 x double>`), bit-exact across all targets. Wrapped by `std/core/simd`. | pure |
| `(subslice_bytes src off len)` | Zero-allocation immutable sub-view of `src[off..off+len]`. Z3 proves `0 <= off`, `0 <= len`, `off + len <= len(src)`. | pure |
| `(subslice_buf src off len)` | Zero-allocation immutable sub-view of `buf[off..off+len]`. Z3 proves bounds. | pure |
| `(new StructName arg0 ...)` | Allocates a fixed-layout struct record. | `alloc` |
| `(get s field)` | Reads struct field `field` from `s`. | pure |
| `(set_field s field val)` | Mutates struct field `field` on `mut`/`mv` `s`. | pure |
| `(make Enum Variant [arg...])` | Constructs an enum variant (`alloc` required only for payload-carrying enums). | pure / `alloc` |
| `(is expr Variant)` | Returns `bool` testing whether `expr` has discriminant `Variant` (valid in contracts). | pure |
| `(tag expr)` | Returns 0-based `i64` variant discriminant (valid in contracts). | pure |
| `(call [ns::]fn arg0 ...)` | Calls a local or cross-plate function (effects propagate transitively). | callee effects |
| `(fn_ref FType [ns::]fn)` | Zero-allocation closure referencing a top-level function whose effects are a subset of `FType`'s `(eff ...)`. | pure |
| `(closure FType [ns::]fn env)` | Capturing closure binding `env` to param 0 of `fn` (effect-subtyped against `FType`). | `alloc` |
| `(lambda FType [(cap (v T)...)] (params ...) body...)` | Inline anonymous closure (pure when `(cap ...)` omitted; requires `alloc` when capturing). Lifted & Z3-verified automatically. | pure / `alloc` |
| `(call_fn cb arg0 ...)` | Invokes any `fn_type` closure value (propagating `FType`'s declared effects to the caller). | `FType` effects |
| `(hole ?name)` | Typed hole for iterative agent synthesis (rejected before emission). | pure |

### First-Class Function Types & Closures

Declare named closure types at module top-level (alongside `struct` and `enum`) with explicit parameter types, capability effect ceiling, and return type:

```lisp
(fn_type IntMapper (params i64) (eff) (ret i64))
(fn_type ClickHandler (params i64) (eff alloc) (ret i64))

; Zero-allocation function reference (works inside pure `(eff)` functions):
(let f1 (fn_ref IntMapper double_val))

; Capturing inline lambda (explicitly typed captures verified by ir_checker & Z3):
(let f2 (lambda IntMapper (cap (base i64) (scale i64)) (params (val x i64))
  (ret (add (mul x scale) base))))

; Stateful mutable-struct capture (mutates fields on a captured struct handle):
(let cb (lambda ClickHandler (cap (st Counter)) (params (val delta i64))
  (let nxt (add (get st n) delta))
  (set_field st n nxt)
  (ret nxt)))

; Uniform indirect invocation across Wasm (call_indirect), x86-64, ARM64, and LLVM:
(let out (call_fn f2 10))
```

Capability effect-row subtyping is enforced statically: a pure function can satisfy an `(eff alloc)` closure type, while passing an `(eff io)` function to an `(eff)` closure type—or calling an `(eff alloc)` closure from a pure function—fails static checking (`E_MISSING_EFFECT`).

---

## 6. Statements, Control Flow & Scoped Arenas

### Bindings, Sequencing & Returns

```lisp
(let x (add a 1))              ; immutable local binding
(let_mut acc 0)                ; mutable local binding
(set acc (add acc x))          ; mutate `let_mut` binding
(do stmt1 stmt2 ...)           ; sequence side-effecting statements
(assert (ge acc 0))            ; Z3 static assertion checked at this program point
(ret expr)                     ; return from function (checked against `(ens ...)`)
```

### Branching (`if` & `switch`)

```lisp
(if (lt x 0)
  (then (ret -1))
  (elif (eq x 0) (ret 0))
  (else (ret 1)))

(switch tag
  (case 0 (ret "zero"))
  (case 1 (ret "one"))
  (case 2 (ret "two"))
  (default (ret "other")))
```

`switch` lowers to dense `br_table` / jump tables for contiguous integer constants and sparse dispatch otherwise.

### Exhaustive Pattern Matching (`match`)

```lisp
(match res
  (case (Ok v) (ret v))
  (case (Err code) (ret (neg code))))
```

- Enforces compile-time exhaustiveness (`E0111`), rejects duplicate variant arms (`E0112`), rejects arms after wildcard `_` (`E0113`), and rejects redundant wildcards (`E0114`).
- Narrows enum discriminants and payload types in Z3 SMT proofs.

### Loops & Total Termination (`for` and `while`)

Structured `(for i lo hi [(inv ...)] body...)` loops automatically infer `lo <= i < hi` inside the loop body, evaluate `hi` once before iteration, forbid mutating `i` (`E0202`), prove structural termination (`decreases (sub hi i)`), and establish `i == hi` on normal exit (when `lo <= hi`):

```lisp
(for i 0 (len data)
  (store_u8 data i 0))

; Optional (inv ...) for accumulators (automatically conjoined with lo <= i <= hi)
(let_mut sum 0)
(for i 0 n
  (inv (and (ge sum 0) (le sum (mul i 255))))
  (set sum (add sum (load_u8 data i))))
```

For general condition-driven loops, use `(while ...)`:

```lisp
(let_mut i 0)
(while
  (inv (and (ge i 0) (le i n)))
  (decreases (sub n i))
  (lt i n)
  (if (eq (load_u8 data i) 0) (then (break)))
  (set i (add i 1)))
```

- `(inv <pred>)` declares the loop invariant proved on entry and preserved across every iteration (and `(continue)`).
- `(decreases <expr>)` proves total termination in Z3 (`measure >= 0` on entry and strictly decreases every back-edge); inferred automatically for `(for ...)`.
- `(break)` and `(continue)` are rejected outside loops (`E0110`).

### Lexical Arena Reclamation (`arena_scope`)

```lisp
(let result
  (arena_scope
    (let scratch (alloc_bytes 65536))
    ...
    (ret 42)))
```

- Saves the linear-memory bump pointer on scope entry and rewinds it automatically on exit, enabling bounded-memory iterative passes (such as multi-pass compilation) with zero GC pauses.
- The checker statically forbids returning or storing any arena-allocated resource that could escape the `arena_scope` (`E0205`).

### Structured Concurrency (`(eff async)`)

```lisp
(scope
  (join
    (let a (call fetch_primary))
    (let b (call fetch_backup)))
  (let fastest (race (call fetch_primary) (call fetch_backup)))
  (do (host async.sleep_ms 10))
  (do (host async.yield)))
```

- `(scope ...)` ensures no task outlives its lexical region.
- `(join ...)` and `(race ...)` statically forbid concurrent mutable aliasing across branches (`E0204`).

---

## 7. Formal Contracts & SMT Proof Modes

Functions may declare pure contracts directly in `.trn`, and `terrane verify` automatically overlays contracts, `## Constants`, and `## Invariants` from `.trn.v.md` (so agent implementations cannot weaken human contracts):

- `(req <pred>)` — Function precondition. Proved at internal call sites and enforced via runtime export guards on exported functions.
- `(ens <pred>)` — Function postcondition (uses `result` for the return value and `(old <expr>)` for pre-call mutable state).
- `(inv <pred>)` — Loop invariant.
- `(decreases <expr>)` — Non-negative strictly decreasing termination measure.
- `(assert <pred>)` — Inline static assertion proved by Z3 (erased in Wasm/native codegen).
- `(ghost_fn <name> (params ...) (eff) [(req ...)] [(ens ...)] [(decreases ...)] (ret <T>) (body ...))` — Zero-cost spec-only pure proof helper verified by Z3 (including recursive induction via `(decreases ...)`), callable only from ghost/contract contexts and `(lemma ...)` statements, and completely erased to 0 bytes in Wasm and native binaries.
- `(lemma <call-expr>)` — Proof-only ghost lemma invocation that checks all callee `(req ...)` preconditions and `(decreases ...)` measures in Z3, introduces the lemma's `(ens ...)` postconditions into the caller's proof context, and erases to 0 bytes in Wasm and native binaries.
- `(forall <var> <lo> <hi> <body>)` — Contract-only universal quantifier lowered to Z3 SMT-LIB2 Array theory over `buf` / `bytes` contents.

Three SMT arithmetic modes are supported (selectable via `--smt-mode` or `- Overflow:` in `.trn.v.md`):

| Mode | Semantics |
| :--- | :--- |
| `unbounded` | Mathematical integers (fastest; default when not specified). |
| `checked` | Proves every signed 64-bit integer operation stays within `[-2^63, 2^63 - 1]` with zero overflow. |
| `bv` | Exact 64-bit two's-complement bit-vector (`(_ BitVec 64)`) semantics matching Wasm & native wrapping/shifts/division. |

---

## 8. Capability Effects & Complete Host Operations Reference

Every function declares its exact effect set in `(eff ...)`. Effects propagate transitively across calls (`E0301`), and contracts must be strictly pure (`E0302`).

| Effect | Host Operations | Description |
| :--- | :--- | :--- |
| *(none)* | — | Pure computation, stack/borrowed buffer reads & writes, math, enums. |
| `alloc` | `(alloc n)`, `(alloc_bytes n)`, `(new ...)`, payload `(make ...)` | Deterministic bump-arena memory allocation. |
| `io` | `io.write_i64`, `io.write_bytes`, `io.write_err`, `io.read_line`, `io.read_stdin`, `io.is_tty`, `io.env_get`, `io.args` | Standard output/error, line-oriented & full stdin, TTY detection, environment lookup, and NUL-delimited process CLI arguments. |
| `clock` | `clock.now`, `clock.now_ns`, `clock.sleep_ms` | Wall-clock / virtual millisecond (`clock.now`) and nanosecond (`clock.now_ns`) timestamps (`i64`) plus millisecond sleep across native OS targets (`clock_gettime`/`nanosleep`, `gettimeofday`/`select`, `GetSystemTimeAsFileTime`/`Sleep`) and Wasm sandboxes. |
| `rng` | `rng.next_i64` | OS CSPRNG entropy (`getrandom`/`getentropy`/`BCryptGenRandom`) in native binaries and seeded deterministic `xorshift64*` PRNG in Wasm sandboxes (`i64`). |
| `async` | `async.sleep_ms`, `async.yield`, `chan.new`, `chan.send`, `chan.recv`, `chan.close`, `chan.len`, `chan.is_closed`, `atomic.load`, `atomic.store`, `atomic.fetch_add`, `atomic.cas`, `thread.spawn`, `thread.join` | Structured `scope`/`join`/`race` concurrency, bounded typed channels, native hardware atomics (`lock xadd`/`lock cmpxchg` on x86-64; ARMv8.0 LL/SC `ldaxr`/`stlxr` on ARM64), and OS threads with per-thread lock-free bump arenas. |
| `fs` | `fs.exists`, `fs.read_bytes`, `fs.write_bytes`, `fs.delete`, `fs.rename`, `fs.open_direct`, `fs.close_fd`, `fs.fallocate`, `fs.pwritev`, `fs.pread`, `fs.fdatasync`, `fs.uring_setup`, `fs.uring_register_bufs`, `fs.uring_submit_batch`, `fs.uring_close`, `fs.list`, `fs.mkdir`, `fs.chmod_exec`, `fs.exec`, `fs.exec_args`, `fs.spawn_args`, `fs.wait_pid`, `fs.exec_replace`, `fs.self_exe` | Path-confined filesystem I/O, atomic file rename/replace, direct positional/vectored I/O (`O_DIRECT`/`F_NOCACHE`/`FILE_FLAG_NO_BUFFERING`, `fallocate`, `pwritev`, `pread`, `fdatasync`), Linux `io_uring` registered-buffer batched I/O (with automatic fallback), directory traversal, executable path resolution, and controlled synchronous or parallel subprocess execution. |
| `http` | `http.get`, `http.post`, `http.request`, `http.last_status`, `http.tls_fetch` | Host-allowlisted HTTP/1.1 & OS-backed TLS (`https://`) client requests. |
| `db` | `db.has`, `db.get`, `db.put`, `db.delete` | Prefix-confined key-value storage. |
| `net` | `net.connect`, `net.send`, `net.recv`, `net.close`, `net.tcp_listen`, `net.tcp_listen_reuseport`, `net.tcp_accept`, `net.tcp_connect`, `net.tcp_set_nonblock`, `net.tcp_poll`, `net.tcp_read`, `net.tcp_recv_into`, `net.tcp_write`, `net.tcp_close`, `net.udp_exchange`, `net.signal_fd` | Address-confined TCP/UDP client and server sockets, non-blocking poll multiplexing, and async-signal-safe shutdown wake-up. |
| `proc` | `proc.spawn`, `proc.exec`, `proc.exec_replace`, `proc.wait`, `proc.kill`, `proc.spawn_piped`, `proc.pipe_write`, `proc.pipe_read`, `proc.pipe_close` | Capability-confined cross-platform subprocess execution, termination, and piped `stdin`/`stdout`/`stderr` streaming (`std/proc/cmd`). |
| `dom` | `js.str`, `js.bytes`, `js.num`, `js.obj`, `js.arr`, `js.to_str`, `js.to_bytes`, `js.to_i64`, `js.to_bool`, `js.get`, `js.set`, `js.get_idx`, `js.push`, `js.call`, `js.new`, `js.fn`, `js.drop` (plus legacy `dom.*`) | Browser WebAssembly generic `js.*` handle micro-kernel (`ext/browser/{js,bridge}`), pure-Terrane DOM/Pave/SSE/WebRTC/Files/Media/WebSocket APIs (`ext/browser/{dom,device}`), and prototype-free `opts.js` interop. |
| `ffi` | `ffi.open`, `ffi.sym`, `ffi.close`, `ffi.call`, `ffi.call_f64`, `ffi.bytes_ptr`, `ffi.buf_ptr`, `ffi.read_bytes`, `ffi.read_cstr`, `ffi.write_bytes`, `ffi.read_i64`, `ffi.write_i64`, `ffi.trampoline`, `ffi.poll_event` | Strict opt-in P/Invoke-style dynamic C FFI (`dlopen`/`LoadLibraryA`) and bounded 16-slot / 64-entry non-re-entrant event-ring callbacks across Linux, macOS, and Windows (`plates/ffi/{cabi,sqlite}`, `plates/ffi/pave_desktop/app`). Never implicitly granted; always flagged as an unverified TCB boundary (`[UNVERIFIED TCB: ffi]` / `"tcb_boundary":"unverified_ffi"`). |
| `smt` | `smt.z3`, `smt.solve` | SMT-LIB2 query dispatch to sibling or system `z3`. |
| `wasm` | `wasm.exec` | Sandboxed WebAssembly module execution (used by Wasm-hosted verification harnesses). |

---

## 9. Compilation Targets & Incremental `.trno` Cache

Terrane compiles verified `.trn` Plates directly—with zero C compiler, zero linker, and zero external runtime:

| Target | Flag | Backend Plate | Output |
| :--- | :--- | :--- | :--- |
| WebAssembly 1.0/2.0 | *(default)* | `compiler/wasm_emit` | Compact `.wasm` module |
| WebAssembly Component | `--component` | `cli/component/emit` | Typed Component Model `.wasm` (`wit`-typed) |
| Linux x86-64 Native | `--native` | `native/x86_64_elf` | Static ELF64 executable (direct `syscall`) |
| Linux ARM64 Native | `--native` | `native/arm64_elf` | Static ELF64 executable (direct `svc #0`) |
| macOS ARM64 Native | `--native` | `native/arm64_macho` | Ad-hoc signed Mach-O executable (`LC_CODE_SIGNATURE`, direct `svc #0x80`) |
| Windows x86-64 Native | `--native` | `native/x86_64_pe` | Native PE32+ console executable (`kernel32.dll` / `ws2_32.dll` IAT) |

Incremental builds cache content-addressed module objects (`.terrane/cache/trno/<blake3>.trno`), compiled target artifacts (`.terrane/cache/artifacts/<blake3>.trno`), and proved Z3 `unsat` verdicts (`.terrane/cache/proofs/<blake3>.ok`). Pass `--no-cache` to bypass caches on `build`, `emit`, `verify`, `prove`, `test`, or `plate verify`.

---

## 10. Compiler Diagnostic Codes

| Code | Category | Meaning |
| :--- | :--- | :--- |
| `E0002`–`E0003` | Parse / Structure | Malformed S-expression, invalid top-level item, or duplicate module/function name. |
| `E0101`–`E0109` | Type & Resolution | Unknown identifier, type mismatch, arity mismatch, unknown struct/field, or invalid operand type. |
| `E0110` | Control Flow | `(break)` or `(continue)` used outside a `(while ...)` loop. |
| `E0111`–`E0114` | Pattern Matching | Non-exhaustive `match`, duplicate variant arm, unreachable arm after `_`, or redundant wildcard. |
| `E0120` | Constants | Duplicate `const` name or collision with a struct/enum name. |
| `E0200`–`E0205` | Ownership & Regions | `val` on resource (`E0200`), use-after-move (`E0201`), mutation through `ref` (`E0202`), mutation of immutable `let`/`const` (`E0203`), exclusive `mut`/async aliasing (`E0204`), or resource escaping `arena_scope` (`E0205`). |
| `E0301`–`E0302` | Capabilities | Missing required effect in `(eff ...)` (`E0301`) or impure operation inside a contract (`E0302`). |
| `E0401`–`E0405` | Complexity Ceilings | Exceeded `_plate.trn.v.md` limits: `Max fn params` (`E0401`), `Max fn branches` (`E0402`), `Max loop depth` (`E0403`), `Max fn lines` (`E0404`), or `Max file lines` (`E0405`). |

---

## 13. Content-Addressed BLAKE3 Semantic Graph

`terrane graph` formats each function canonically (stripping comments and whitespace differences) and hashes it with **BLAKE3**. The semantic graph tracks active `name -> hash` bindings, call-graph edges, and transitive reverse dependents invalidated by any atomic function edit—driving incremental `terrane mcp` patches and `.terrane/cache/` `.trno` / Z3 proof caches.
