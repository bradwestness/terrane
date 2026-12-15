# Verification & WebAssembly AOT

## Z3 SMT Verification (`smt_vcgen.wasm` + `terrane-smt`)

Terrane's self-hosted `compiler/bootstrap/smt_vcgen.wasm` lowers each function into path-sensitive, interprocedural SMT-LIB2 verification conditions and `terrane-smt` solves each obligation independently via `z3 -in -smt2`:

- **Postconditions (`ens`):** Verified at every `(ret ...)` path under the function's preconditions and branch guards.
- **Call-site preconditions (`req`):** Verified before every `(call callee ...)`, after which the callee's `ens` clauses are assumed for the return value.
- **Division/remainder safety (`div_non_zero`):** Every `(div a b)` / `(rem a b)` proves `b != 0`.
- **Linear-memory safety (`alloc_non_negative`, `buf_bounds`, `copy_bytes_bounds`):** Every `(alloc n)` / `(alloc_bytes n)` proves `n >= 0`, every `(load buf i)` / `(store buf i v)` proves `0 <= i < len(buf)`, and bulk `copy_bytes` proves source and destination ranges.
- **Loop invariants (`loop_invariant_entry`, `loop_invariant_preserved`):** Verifies base case on entry and inductive preservation across a havoc'd iteration over mutated loop variables.
- **Async & capability bounds:** Proves `async.sleep_ms >= 0`, `1 <= chan.new <= 1024`, and sound nondeterministic `(race ...)` branch merges.
- **Inline assertions (`assert`):** Proved at the exact program point, then assumed for subsequent statements.

When any obligation fails (`sat`), `terrane-smt` queries `(get-value ...)` and returns a structured JSON counterexample mapping parameter names to concrete failing inputs.

## Direct WebAssembly Emission (`wasm_emit.wasm`)

- Terrane's self-hosted `compiler/bootstrap/wasm_emit.wasm` directly emits compact, zero-GC WebAssembly 1.0/2.0 binaries validated by `wasmparser::Validator`.
- **Automatic runtime `(req ...)` export guards:** Every exported function with `(req ...)` clauses automatically routes external/host calls through a zero-local runtime precondition wrapper (`unreachable` on violation), while Z3-proved intra-module calls target the unguarded internal body at zero overhead.
- **Checked bump-allocated linear memory arenas:** Modules using `buf`/`bytes`/structs/payload enums emit a growable linear memory (1–64 MiB) plus global `__terrane_heap_ptr` (starting at byte 16), packing buffer handles as `(ptr << 32) | len` in `i64`. Every `alloc`/`alloc_bytes` enforces an unsigned 64 MiB count guard (`i64.gt_u`) before `i32.wrap_i64` to trap negative or 32-bit-wrapping counts before linear memory is touched.
- **Least-privilege imports & spec-driven visibility:** Pure modules emit **zero** host imports, only invoked host ops are imported from `"env"`, and `plate_linker.wasm::filter_wasm_exports` strips private helper functions from Section 7 so only `.trn.md`-declared functions are exported.

## Deterministic Wasmtime Sandbox & Cranelift AOT

- **Instruction Fuel Profiling:** Enables `consume_fuel(true)` to enforce deterministic execution budgets and report exact instruction fuel consumed.
- **Virtualized Capabilities (`SimFs`, `SimHttp`, `SimDb`, `SimChan`, `SimNet`):** All host capabilities (`io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`) run against zero-ambient-authority deterministic virtual runtimes for bit-identical replay and multi-seed chaos testing (`### Simulate`).
- **Process-wide Compiled Module Cache:** `terrane-wasm` compiles each `.wasm` binary once via Cranelift while isolating every call in a fresh `Store` and `Instance`.
- **Cranelift AOT (`.cwasm`):** `terrane emit <file> -o out.cwasm --aot` precompiles `.wasm` into native x86_64/ARM64 machine code ahead of time via `Engine::precompile_module`.

See [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] for the full mechanical verification architecture.
