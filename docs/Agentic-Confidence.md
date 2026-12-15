# Agentic Coding Confidence (The Five Pillars)

Terrane's goal is **mechanical coding confidence**: letting humans author concise [`.trn.md` boundary specs](Spec-Format) and letting AI coding agents implement and iterate on canonical `.trn` modules—without relying on human line-by-line code review or expensive multi-round LLM-vs-LLM review loops.

Static type checking, linear ownership, capability confinement, and Z3 proofs already eliminate entire classes of bugs inside `.trn` (buffer overruns, use-after-move, data races, undeclared side effects, and missing match arms). The **Five Pillars of Mechanical Verification** systematically close every remaining gap between "proved in Z3" and "safe to ship in production":

| Pillar | What It Guarantees Mechanically | Status |
| :--- | :--- | :--- |
| **1. Runtime `(req ...)` Export Guards & Checked Allocations** | Every exported Wasm function automatically validates its `(req ...)` preconditions at runtime (trapping with `unreachable` on violation while internal Z3-proved calls run at zero overhead). `alloc` / `alloc_bytes` enforce an unsigned 64 MiB count bound before `i32.wrap_i64` to eliminate negative or 32-bit-wrapping allocations. | **Live** |
| **2. Overflow & `(_ BitVec 64)` Proof Mode** | Three SMT proof modes in self-hosted `smt_vcgen.wasm` (`int`, `checked` 64-bit signed overflow + 64 MiB `alloc` obligations, and pure `(_ BitVec 64)` exact Wasm two's-complement wrapping, truncating `bvsdiv`/`bvsrem`, masked shifts, and `div_no_overflow`), selectable via CLI (`--overflow` / `--smt-mode`), MCP (`smt_mode`), `.trn.md` (`- Overflow: checked \| bv64`), and monotonic `_plate.trn.md` ceilings. | **Live** |
| **3. Loop Termination `(decreases ...)` & Extremal Budget Stress** | Proves loop termination in Z3 via pure integer `(decreases <expr>)` measures (`loop_decreases_non_negative` and `loop_decreases_strict` across bodies and `continue`, across `int`/`checked`/`bv64` modes) and auto-synthesizes worst-case boundary tuples from `.trn.md` `Given` bounds during `terrane verify` so `Fuel` and `Memory` ceilings hold at maximum scale, not just small examples. | **Live** |
| **4. Structured `bytes`/Algebraic Fuzzing & Quantified Contracts** | Extends `.trn.md` with structured `bytes`, printable `ascii`, `buf` (with optional `elem` ranges), and multi-variable deterministic corpus/mutation fuzzing, round-trip & differential `#### Property` rules (e.g. `decrypt(encrypt(s, k), k) == s`, `fast(s) == ref(s)`), and contract-only `(forall <var> <lo> <hi> <body>)` Z3 slice invariants & postconditions backed by SMT-LIB2 Array theory (`select`/`store`) across `int`, `checked`, and `bv64` modes. | **Live** |
| **5. Minimal Frozen Host Kernel & Typed WIT ABI** | Keeps all compiler, spec, linking, value/oracle, and docgen logic inside verified self-hosted `.wasm` passes and replaces hand-rolled host TLV decoders with typed WebAssembly Component Model WIT bindings. | **In Progress** |

## Self-Hosted Architecture (`11 / 11` Fixed-Point Passes)

Terrane's compiler and verification toolchain is self-hosted: all **11** compiler passes live in `plates/compiler/.trn/*.trn`, are governed by `plates/compiler/_plate.trn.md`, and run from bit-exact `Stage 2 == Stage 3` fixed-point `.wasm` seeds in `plates/compiler/.trn/bootstrap/` (`286 KB` total, `10,000+` combined Z3 proofs):

- **Core compiler:** `sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`
- **Spec, Plate & tooling:** `spec_parser`, `spec_values`, `spec_verify`, `plate_linker`, `orchestrator`, `doc_emit`

Verify bit-exact self-compilation locally at any time:

```bash
cargo run --release -- bootstrap --check
```

Only the thin safe-Rust host kernel (`unsafe_code = "forbid"`) remains in `crates/` to host Wasmtime's deterministic capability sandbox, invoke Z3, and serve the CLI / MCP interface—and it continues shrinking as remaining workspace and linking glue moves into self-hosted `.trn` passes.
