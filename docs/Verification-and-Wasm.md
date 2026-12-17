# Verification & WebAssembly AOT

## Z3 SMT Verification (`smt_vcgen.wasm` + `terrane::smt`)

Terrane's self-hosted `plates/compiler/.trn/bootstrap/smt_vcgen.wasm` lowers each function into path-sensitive, interprocedural SMT-LIB2 verification conditions and `terrane::smt` solves each obligation independently via `z3 -in -smt2`:

- **Postconditions (`ens`):** Verified at every `(ret ...)` path under the function's preconditions and branch guards.
- **Call-site preconditions (`req`):** Verified before every `(call callee ...)`, after which the callee's `ens` clauses are assumed for the return value.
- **Division/remainder safety (`div_non_zero`):** Every `(div a b)` / `(rem a b)` proves `b != 0`.
- **Linear-memory safety & quantified slice contracts (`alloc_non_negative`, `buf_bounds`, `copy_bytes_bounds`, SMT Array theory):** Every `(alloc n)` / `(alloc_bytes n)` proves `n >= 0`, every `(load buf i)` / `(store buf i v)` proves `0 <= i < len(buf)`, and bulk `copy_bytes` proves source and destination ranges. `smt_vcgen.wasm` models `buf` and `bytes` element contents with SMT-LIB2 Array theory (`(Array Int Int)` / `(Array (_ BitVec 64) (_ BitVec 64))`, `select`/`store`, branch phi merges, and sound loop havoc), enabling contract-only `(forall <var> <lo> <hi> <body>)` loop invariants and postconditions (and `.trn.v.md` `forall(i, 0, len(result), load(result, i) == v)`) to prove element-wise slice properties and catch off-by-one or wrong-store bugs in Z3.
- **Structured `bytes`/`ascii`/`buf` fuzzing & algebraic/differential `#### Property` verification:** `.trn.v.md` specs can declare multi-variable deterministic corpus + bit-flip mutation generators (`bytes`, `ascii`, `buf` with element bounds, and `int` ranges) to verify round-trip (`decode(encode(s, k), k) == s`), involution, and differential (`fast(s) == ref(s)`) properties directly on the compiled `.wasm` binary with exact failing input witnesses.
- **Loop invariants & termination (`loop_invariant_entry`, `loop_invariant_preserved`, `loop_decreases_non_negative`, `loop_decreases_strict`):** Verifies base case on entry and inductive preservation across a havoc'd iteration over mutated loop variables; optional pure integer `(decreases <expr>)` clauses prove total loop termination in Z3 (`v0 >= 0` on entry and `v1 < v0` across the body and every `continue` path, in `unbounded`, `checked`, and `bv` modes).
- **Extremal boundary budget stress:** Whenever a `.trn.v.md` spec declares `Fuel:` or `Memory:` limits, `terrane verify` extracts finite `[lo, hi]` scalar and `len(buf)`/`len(bytes)` domains (including transitive relational bounds) from `Given` preconditions, filters valid extremal corner tuples, and executes them in Wasmtime to catch worst-case fuel or memory blowups automatically.
- **Async & capability bounds:** Proves `async.sleep_ms >= 0`, `1 <= chan.new <= 1024`, and sound nondeterministic `(race ...)` branch merges.
- **Arithmetic proof modes (`--smt-mode <unbounded|checked|bv>` / `--overflow` / `.trn.v.md` `- Overflow:`):**
  - `unbounded` *(default)*: Fast unbounded mathematical `Int` reasoning.
  - `checked` (`--overflow`): Constrains `i64`/`i32` parameters and buffer lengths (`<= 64 MiB`), emits `add_no_overflow`, `sub_no_overflow`, `mul_no_overflow`, `neg_no_overflow`, `div_no_overflow`, `rem_no_overflow`, and `alloc_size_bound` proof obligations, and returns concrete overflowing counterexamples.
  - `bv`: Encodes integer arithmetic directly in pure SMT-LIB2 `(_ BitVec 64)` (zero `int2bv` overhead), matching WebAssembly `i64` two's-complement wrapping, truncating signed `bvsdiv`/`bvsrem`, `r & 63` masked shifts, `div_no_overflow` (`i64::MIN / -1`), and 64 MiB `alloc_size_bound` bit-for-bit, with signed decimal counterexample decoding.
  - Directory `_plate.trn.v.md` ceilings enforce `- Overflow:` monotonically (child specs inherit parent policy automatically and cannot weaken `checked` or `bv` back to `unbounded`).
- **Inline assertions (`assert`):** Proved at the exact program point, then assumed for subsequent statements.

When any obligation fails (`sat`), `terrane::smt` queries `(get-value ...)` and returns a structured JSON counterexample mapping parameter names to concrete failing inputs.

## Direct WebAssembly Emission (`wasm_emit.wasm`)

- Terrane's self-hosted `plates/compiler/.trn/bootstrap/wasm_emit.wasm` directly emits compact, zero-GC WebAssembly 1.0/2.0 binaries validated by `wasmparser::Validator`.
- **Automatic runtime `(req ...)` export guards:** Every exported function with `(req ...)` clauses automatically routes external/host calls through a zero-local runtime precondition wrapper (`unreachable` on violation), while Z3-proved intra-module calls target the unguarded internal body at zero overhead.
- **Checked bump-allocated linear memory arenas:** Modules using `buf`/`bytes`/structs/payload enums emit a growable linear memory (1–64 MiB) plus global `__terrane_heap_ptr` (starting at byte 16), packing buffer handles as `(ptr << 32) | len` in `i64`. Every `alloc`/`alloc_bytes` enforces an unsigned 64 MiB count guard (`i64.gt_u`) before `i32.wrap_i64` to trap negative or 32-bit-wrapping counts before linear memory is touched.
- **Least-privilege imports & spec-driven visibility:** Pure modules emit **zero** host imports, only invoked host ops are imported from `"env"`, and `plate_linker.wasm::filter_wasm_exports` strips private helper functions from Section 7 so only `.trn.v.md`-declared functions are exported.

## Deterministic Wasmtime Sandbox & Cranelift AOT

- **Instruction Fuel Profiling:** Enables `consume_fuel(true)` to enforce deterministic execution budgets and report exact instruction fuel consumed.
- **Virtualized Capabilities (`SimFs`, `SimHttp`, `SimDb`, `SimChan`, `SimNet`):** All host capabilities (`io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`) run against zero-ambient-authority deterministic virtual runtimes for bit-identical replay and multi-seed chaos testing (`### Simulate`).
- **Process-wide Compiled Module & Linker Cache:** `terrane::wasm` compiles each `.wasm` binary once via Cranelift and caches capability-masked `Linker` instances while isolating every call in a fresh `Store` and `Instance`.
- **Cranelift AOT (`.cwasm`) & Release Mode (`--release`):**
  - `terrane build --aot --release`, `terrane emit --aot --release`, `terrane run --release`, and `terrane serve --release` run on a dedicated release Wasmtime engine (`OptLevel::Speed`, per-instruction fuel metering disabled, and optional low-overhead epoch interruption for HTTP request timeouts).
  - `terrane verify` and `terrane test` reject `--release` so `- Fuel:` budgets and deterministic instruction profiling can never be bypassed.
  - Benchmark Terrane Debug vs. Release vs. native `rustc -O` locally with `cargo run --release --example bench_release`.

## WebAssembly Component Model & Shared-Nothing Composition

Any verified Terrane module or executable Plate can be emitted as a standards-compliant, `wasmparser`-validated WebAssembly Component Model binary (`\0asm\x0d\x00\x01\x00`) with Canonical ABI lifting/lowering and typed WIT bindings (zero bespoke TLV framing):

```bash
# Build an executable Plate or emit a single module as a WebAssembly Component
terrane build greeter --component -o greeter.component.wasm
terrane emit plates/examples/.trn/order_fsm.trn --component -o order_fsm.component.wasm

# Precompile a Component to native Cranelift AOT machine code
terrane build greeter --component --aot --release -o greeter.cwasm

# Run any Component .wasm directly (auto-detected via \0asm\x0d\x00\x01\x00)
terrane run greeter.component.wasm -- Alice

# Compose standalone Components with isolated linear memories (zero diamond-dep conflicts)
terrane plate compose app.component.wasm --dep clock=fake_clock.component.wasm -o composed.wasm
```

- **Full Terrane Type Coverage:** Maps `i64`/`i32`/`bool`/`unit` to WIT `s64`/`s32`/`bool`/void, `bytes`/`buf` to `list<u8>`/`list<s64>`, pure multi-value and arena `struct`s to WIT `record`s, unit `enum`s to WIT `enum`s, and payload `enum`s (including multi-field variants) to WIT `variant`s.
- **Typed Capability Attenuation:** Host capabilities (`io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`) lower to standard kebab-case WIT imports matching `terrane wit`, enforced by `allowed_effects_mask` before instantiation.
- **Zero Diamond-Dependency Conflicts:** `terrane plate compose` embeds each provider as a nested Component (Section 4) with its own isolated linear memory and arena, enabling capability virtualization, conflicting transitive versions, and polyglot WIT interop.

See [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] for the full mechanical verification architecture.
