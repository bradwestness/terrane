# Agentic Coding Confidence

Terrane is designed so humans author and review concise Executable Markdown specs (`.trn.v.md`) while AI coding agents write the `.trn` implementations—**without relying on line-by-line human code review or multi-round LLM review loops**.

Instead of asking another LLM to guess whether an implementation is safe or matches its spec, Terrane enforces five mechanical verification pillars directly in its self-hosted compiler and runtime:

| Pillar | Guarantee | Status |
| :--- | :--- | :--- |
| **1. Runtime `(req ...)` Export Guards & Checked Allocations** | Exported Wasm functions automatically validate `(req ...)` preconditions at runtime (trapping via `unreachable` on bad host inputs, with zero overhead on Z3-proved internal calls). Every `alloc`/`alloc_bytes` enforces an unsigned 64 MiB count guard before `i32.wrap_i64`. | **Live** |
| **2. Overflow & `(_ BitVec 64)` Proof Modes** | Self-hosted `smt_vcgen.wasm` supports three proof modes: `int` (unbounded integers), `checked` (`--overflow`, proving 64-bit signed arithmetic & 64 MiB allocation bounds), and pure `(_ BitVec 64)` (`bv64`, exact Wasm two's-complement wrapping, truncating `bvsdiv`/`bvsrem`, masked shifts, and `div_no_overflow`), selectable per CLI, MCP, `.trn.v.md` (`- Overflow:`), and monotonic `_plate.trn.v.md` ceilings. | **Live** |
| **3. Loop Termination `(decreases ...)` & Extremal Budget Stress** | Pure integer `(decreases <expr>)` clauses prove total loop termination in Z3 across loop bodies and `continue` in all three proof modes. During `terrane verify`, extremal boundary tuples are synthesized automatically from `Given` domains so `Fuel` and `Memory` limits hold at worst-case scale. | **Live** |
| **4. Structured `bytes`/Algebraic Fuzzing & Quantified Slice Contracts** | Multi-variable deterministic corpus/mutation generators (`bytes`, `ascii`, `buf`, `int`) verify round-trip and differential `#### Property` rules (`decrypt(encrypt(s, k), k) == s`) via self-hosted `orchestrator.wasm::eval_prop_step`, complemented by contract-only `(forall <var> <lo> <hi> <body>)` Z3 slice postconditions backed by SMT-LIB2 Array theory. | **Live** |
| **5. Minimal Host Kernel & Post-Rust Self-Hosting** | All **12 / 12** compiler, optimizer, spec, linking, verification, value/oracle, and docgen passes run self-hosted in `.wasm`, shrinking the safe-Rust host toward a minimal Wasmtime + Z3 kernel and typed WIT bindings (with self-hosted `plates/cli/` and native emission on the [Roadmap](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md)). | **In Progress** |

## Self-Hosted Architecture (`12 / 12` Fixed-Point Passes)

All **12** compiler, optimizer, and verification passes live in `plates/compiler/.trn/*.trn`, are governed by `plates/compiler/_plate.trn.v.md`, and execute from bit-exact `Stage 2 == Stage 3` fixed-point `.wasm` seeds in `plates/compiler/.trn/bootstrap/` (**`415 KB` total**, **`11,000+` combined Z3 proofs**, **`100%` loops proved terminating**):

- **Core compiler & optimizer:** `sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `ir_opt`, `wasm_emit`
- **Spec, Plate & verification tooling:** `spec_parser`, `spec_values`, `spec_verify`, `plate_linker`, `orchestrator`, `doc_emit`

Verify bit-exact self-compilation locally at any time:

```bash
cargo run --release -- bootstrap --check
```

Only a thin safe-Rust host kernel (`unsafe_code = "forbid"`) remains in `crates/` to host Wasmtime's deterministic capability sandbox, invoke Z3, and serve the CLI / MCP interface.
