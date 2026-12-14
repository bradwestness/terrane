# Verification & WebAssembly AOT

## Z3 SMT Verification (`terrane-smt`)

`terrane-smt` lowers each function into path-sensitive SMT-LIB2 verification conditions and solves each obligation independently via `z3 -in -smt2`:

- **Postconditions (`ens`):** Verified at every `(ret ...)` path under the function's preconditions and branch guards.
- **Call-site preconditions (`req`):** Verified before every `(call callee ...)`, after which the callee's `ens` clauses are assumed for the return value.
- **Division/remainder safety (`div_non_zero`):** Every `(div a b)` / `(rem a b)` proves `b != 0`.
- **Linear-memory safety (`alloc_non_negative`, `buf_bounds`):** Every `(alloc n)` proves `n >= 0`, and every `(load buf i)` / `(store buf i v)` proves `0 <= i < len(buf)`.
- **Loop invariants (`loop_invariant_entry`, `loop_invariant_preserved`):** Verifies base case on entry and inductive preservation across a havoc'd iteration over mutated loop variables.
- **Inline assertions (`assert`):** Proved at the exact program point, then assumed for subsequent statements.

When any obligation fails (`sat`), `terrane-smt` queries `(get-value ...)` and returns a structured JSON counterexample mapping parameter names to concrete failing inputs.

## Direct WebAssembly Emission (`terrane-wasm`)

- Uses `wasm-encoder` to emit compact, zero-GC WebAssembly binaries and validates every emitted binary with `wasmparser::Validator`.
- **Least-privilege imports:** Pure modules emit **zero** host imports. Only host operations actually invoked by the module are imported from `"env"`.
- **Bump-allocated linear memory arenas:** Modules using `buf` emit a linear memory plus global `__terrane_heap_ptr` (starting at byte 16), packing buffer handles as `(ptr << 32) | len` in `i64`.

## Deterministic Wasmtime Sandbox & Cranelift AOT

- **Instruction Fuel Profiling:** Enables `consume_fuel(true)` to enforce deterministic execution budgets and report exact instruction fuel consumed.
- **Virtualized Capabilities:** `io.write_i64` captures outputs in `io_log`, `clock.now` ticks a deterministic virtual clock, and `rng.next_i64` draws from a seeded xorshift64* PRNG.
- **Cranelift AOT (`.cwasm`):** `terrane emit <file> -o out.cwasm --aot` precompiles `.wasm` into native x86_64/ARM64 machine code ahead of time via `Engine::precompile_module`.
