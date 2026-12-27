# Verification, WebAssembly & Native AOT

## Z3 SMT Verification (`smt_vcgen` + `terrane-verify`)

Terrane's self-hosted `plates/compiler/.trn/smt_vcgen/` lowers each function into path-sensitive, interprocedural SMT-LIB2 verification conditions and `terrane-verify` solves obligations via batched `(reset)` sessions in `z3 -in -smt2` (parallelized across CPU cores via `-j`/`--jobs`, caching proved `unsat` verdicts by BLAKE3 hash in `.terrane/cache/proofs/`, and supporting `--z3 wasm` / `--z3 <solver.wasm>` fallback via Terrane's built-in WASI runtime):

- **Postconditions (`ens`):** Verified at every `(ret ...)` path under the function's preconditions and branch guards.
- **Call-site preconditions (`req`):** Verified before every `(call callee ...)`, after which the callee's `ens` clauses are assumed for the return value.
- **Division/remainder safety (`div_non_zero`):** Every `(div a b)` / `(rem a b)` proves `b != 0`.
- **Linear-memory safety & quantified slice contracts (`alloc_non_negative`, `buf_bounds`, `copy_bytes_bounds`, SMT Array theory):** Every `(alloc n)` / `(alloc_bytes n)` proves `n >= 0`, every `(load buf i)` / `(store buf i v)` proves `0 <= i < len(buf)`, and bulk `copy_bytes` proves source and destination ranges. `smt_vcgen` models `buf` and `bytes` element contents with SMT-LIB2 Array theory (`(Array Int Int)` / `(Array (_ BitVec 64) (_ BitVec 64))`, `select`/`store`, branch phi merges, and sound loop havoc), enabling contract-only `(forall <var> <lo> <hi> <body>)` loop invariants and postconditions to prove element-wise slice properties and catch off-by-one or wrong-store bugs in Z3.
- **Structured `bytes`/`ascii`/`buf` fuzzing & algebraic/differential `#### Fuzz` / `#### Property` verification:** `.trn.v.md` specs can declare multi-variable deterministic corpus + bit-flip mutation generators (`bytes`, `ascii`, `buf` with element bounds, and `int` ranges) to verify round-trip (`decode(encode(s, k), k) == s`), involution, and differential (`fast(s) == ref(s)`) properties with exact failing input witnesses.
- **Loop invariants & termination (`loop_invariant_entry`, `loop_invariant_preserved`, `loop_decreases_non_negative`, `loop_decreases_strict`):** Verifies base case on entry and inductive preservation across a havoc'd iteration over mutated loop variables; optional pure integer `(decreases <expr>)` clauses prove total loop termination in Z3 (`v0 >= 0` on entry and `v1 < v0` across the body and every `continue` path, in `unbounded`, `checked`, and `bv` modes).
- **Async & capability bounds:** Proves `async.sleep_ms >= 0`, `1 <= chan.new <= 1024`, and sound nondeterministic `(race ...)` branch merges.
- **Arithmetic proof modes (`--smt-mode <unbounded|checked|bv>` / `--overflow` / `.trn.v.md` `- Overflow:`):**
  - `unbounded` *(default)*: Fast unbounded mathematical `Int` reasoning.
  - `checked` (`--overflow`): Constrains `i64`/`i32` parameters and buffer lengths (`<= 64 MiB`), emits `add_no_overflow`, `sub_no_overflow`, `mul_no_overflow`, `neg_no_overflow`, `div_no_overflow`, `rem_no_overflow`, and `alloc_size_bound` proof obligations, and returns concrete overflowing counterexamples.
  - `bv`: Encodes integer arithmetic directly in pure SMT-LIB2 `(_ BitVec 64)` (zero `int2bv` overhead), matching exact `i64` two's-complement wrapping, truncating signed `bvsdiv`/`bvsrem`, `r & 63` masked shifts, `div_no_overflow` (`i64::MIN / -1`), and 64 MiB `alloc_size_bound` bit-for-bit, with signed decimal counterexample decoding.
  - Directory `_plate.trn.v.md` ceilings enforce `- Overflow:` monotonically (child specs inherit parent policy automatically and cannot weaken `checked` or `bv` back to `unbounded`).
- **Inline assertions (`assert`):** Proved at the exact program point, then assumed for subsequent statements.

When any obligation fails (`sat`), `terrane-verify` queries `(get-value ...)` and emits a structured JSON counterexample mapping parameter names to concrete failing inputs.

## Direct WebAssembly Emission (`compiler/wasm_emit`)

- Terrane's self-hosted `plates/compiler/.trn/wasm_emit/` directly emits compact, zero-GC WebAssembly 1.0/2.0 binaries (including Table 0 exported as `__indirect_function_table`, Element section 9, and `call_indirect` for first-class closures).
- **Automatic runtime `(req ...)` export guards:** Every exported function with `(req ...)` clauses automatically routes external/host calls through a zero-local runtime precondition wrapper (`unreachable` on violation), while Z3-proved intra-module calls target the unguarded internal body at zero overhead.
- **Checked bump-allocated linear memory arenas:** Modules using `buf`/`bytes`/structs/payload enums emit a growable linear memory (1–64 MiB) plus global `__terrane_heap_ptr` (starting at byte 16), packing buffer handles as `(ptr << 32) | len` in `i64`. Every `alloc`/`alloc_bytes` enforces an unsigned 64 MiB count guard (`i64.gt_u`) before `i32.wrap_i64` to trap negative or 32-bit-wrapping counts before linear memory is touched.
- **Least-privilege imports & spec-driven visibility:** Pure modules emit **zero** host imports, only invoked host ops are imported from `"env"`, and `plate_linker::filter_wasm_exports` strips private helper functions from Section 7 so only `.trn.v.md`-declared functions are exported.

## Direct Native Bare-Metal AOT (`plates/native/*`)

Terrane compiles verified `.trn` modules directly to standalone native executables with **zero C compiler, zero linker, and zero external runtime** via four target-isolated native backends:

- **Linux x86-64 (`native/x86_64_elf`):** Static ELF64 executables with direct Linux `syscall` runtime stubs.
- **Linux ARM64 (`native/arm64_elf`):** Static ELF64 executables with 4 KB-aligned `ADRP+ADD` code placement and direct Linux `svc #0` syscalls.
- **macOS ARM64 (`native/arm64_macho`):** Mach-O 64-bit executables with inline SHA-256 `LC_CODE_SIGNATURE` ad-hoc signing (zero `codesign` required) and Darwin `svc #0x80` syscalls.
- **Windows x86-64 (`native/x86_64_pe`):** PE32+ console executables importing `kernel32.dll` and `ws2_32.dll` via deterministic `.idata` IAT (zero MSVC / `link.exe` / CRT).

**Per-thread high-water-mark lazy arena zeroing:** Each native worker reserves its linear-memory arena lazily via `mmap` / `VirtualAlloc` and tracks a per-thread high-water mark at `[arena_end - 8]` (with OOM guarded at `arena_end - 16`). Virgin OS-zeroed pages above the high-water mark are never eagerly zero-written or faulted into RSS, while reused bytes after lexical `arena_scope` reclamation are deterministically zeroed in `[ptr .. min(new_ptr, hwm))`. This cut Terrane's 64-worker HttpArena memory footprint by up to **95.1%** with neutral-to-faster throughput.

Per-module `.trno` objects (`.terrane/cache/trno/`) and compiled target artifacts (`.terrane/cache/artifacts/`) are cached by BLAKE3 hash (isolated per target) so edits recompile only the affected subgraph. Cross-compilation for any of the four native binary formats works from any host OS via `--target <linux-x86_64|linux-arm64|macos-arm64|windows-x86_64>`, and CPU-bound kernels can optionally emit Z3-annotated opaque-pointer LLVM IR via `--target llvm` (compile with `clang -O3 out.ll -o out` for SIMD auto-vectorization).

### 64-Core HttpArena Benchmarks (`v0.15.0`)

Measured on [HttpArena](https://http-arena.com/) (64-core AMD Ryzen Threadripper PRO 3995WX, Ubuntu 24.04) with full Z3 verification enabled during the container build (`1,626 / 1,626` proofs, zero `--no-verify`) and **170 / 170** HTTP/1.1 spec compliance:

| Profile | Conns | Throughput | Avg / p99 Latency | Memory (RSS) | Notes |
| --- | ---: | ---: | ---: | ---: | --- |
| `baseline` | 4,096 | **3,822,383 req/s** | 1.07 ms / 2.30 ms | **63 MiB** | **#1 lowest RAM** of 237 frameworks (-92.9% vs `v0.14.0`) |
| `async-db` (PostgreSQL) | 1,024 | **404,712 req/s** | 2.53 ms / 12.10 ms | **62 MiB** | **#1 overall RPS** & **#1 lowest RAM** of 71 frameworks |
| `latency-1m` (1M RPS) | 1,024 | 997,904 req/s | 88.9 µs / **160 µs** | **43 MiB** | #5 lowest RAM of 226 (-95.0%), `20.19 µs` CPU/req |
| `latency-10k` | 1,024 | 9,983 req/s | 66.3 µs / **104 µs** | **42 MiB** | #1 Engine Gold · #8 lowest RAM of 227 (-95.1%) |
| `limited-conn` | 4,096 | 2,741,214 req/s | 1.37 ms / 2.53 ms | **77 MiB** | #12 lowest RAM of 237 (-91.4%) |
| `json-comp` | 4,096 | 251,979 req/s | 16.25 ms / 47.50 ms | **72 MiB** | On-the-fly pure-Terrane gzip/Brotli (-91.9% RAM) |

## Pure-Terrane Wasm Runtime & Streaming Near-Native Wasm AOT (`plates/runtime/`)

Terrane executes arbitrary Core WebAssembly 1.0, WASI Preview 1 (including 29 syscalls and `--fs-root` / `--fs-read-only` path-confined sandboxes), and WebAssembly Component binaries with zero external runtime dependencies:

- **Deterministic Interpreter (`plates/runtime/wasm`):** Fuel-metered, memory-bounded stack-machine interpreter with bit-exact IEEE-754 `f32`/`f64`, full WASI Preview 1, and shared-nothing multi-Component execution (`terrane run app.wasm`).
- **Streaming Near-Native Wasm-to-Native AOT (`plates/runtime/wasm_aot`):** Direct bytecode-to-machine-code streaming compilers (`x64_stream` for Linux/Windows x86-64; `a64_stream` for Linux/macOS ARM64) featuring pinned linear-memory registers, inline overflow-free bounds-checked loads/stores, a compile-time Virtual Operand Stack (`VStack`) with direct hardware FP accumulator tracking (`VK_FACC`/`AVS_FACC`), register-pinned hot locals, and baseline hardware SSE2 / ARM64 scalar FP across all 70 IEEE-754 `f32`/`f64` + `0xfc 0..7` saturating truncation opcodes (`245x`–`657x` faster than the interpreter; build standalone native binaries with `terrane build app.wasm --native -o app` or run cached with `terrane run app.wasm --aot`).

## WebAssembly Component Model & Shared-Nothing Composition

Any verified Terrane module or executable Plate can be emitted as a standards-compliant WebAssembly Component Model binary (`\0asm\x0d\x00\x01\x00`) with Canonical ABI lifting/lowering and typed WIT bindings (zero bespoke TLV framing):

```bash
# Build an executable Plate or emit a single module as a WebAssembly Component
terrane build examples/greeter --component -o greeter.component.wasm
terrane emit examples/snippets/.trn/order_fsm.trn --component -o order_fsm.component.wasm

# Build a standalone native executable for the host OS/CPU
terrane build examples/greeter --native -o greeter

# Compose standalone Components with isolated linear memories (zero diamond-dep conflicts)
terrane plate compose app.component.wasm --dep clock=fake_clock.component.wasm -o composed.wasm
```

- **Full Terrane Type Coverage:** Maps `i64`/`i32`/`bool`/`unit` to WIT `s64`/`s32`/`bool`/void, `bytes`/`buf` to `list<u8>`/`list<s64>`, pure multi-value and arena `struct`s to WIT `record`s, unit `enum`s to WIT `enum`s, and payload `enum`s (including multi-field variants) to WIT `variant`s.
- **Typed Capability Attenuation:** Host capabilities (`io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`) lower to standard kebab-case WIT imports matching `terrane wit`, enforced by `allowed_effects_mask`.
- **Zero Diamond-Dependency Conflicts:** `terrane plate compose` embeds each provider as a nested Component (Section 4) with its own isolated linear memory and arena, enabling capability virtualization, conflicting transitive versions, and polyglot WIT interop.

See [[Agentic Confidence (5 Pillars)|Agentic-Confidence]] for the full mechanical verification architecture.
