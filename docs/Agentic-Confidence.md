# Agentic Coding Confidence

Terrane is designed so humans author and review concise VerifiedMark specs (`.trn.v.md`) while AI coding agents write the `.trn` implementations—**without relying on line-by-line human code review or multi-round LLM review loops**.

Instead of asking another LLM to guess whether an implementation is safe or matches its spec, Terrane enforces five mechanical verification pillars directly in its self-hosted compiler and runtime:

| Pillar | Guarantee | Status |
| :--- | :--- | :--- |
| **1. Runtime `(req ...)` Export Guards & Checked Allocations** | Exported functions automatically validate `(req ...)` preconditions at runtime (trapping on bad host inputs, with zero overhead on Z3-proved internal calls). Every `alloc`/`alloc_bytes` enforces an unsigned 64 MiB count guard before linear memory is touched. | **Live** |
| **2. Overflow & `(_ BitVec 64)` Proof Modes** | Self-hosted `smt_vcgen` supports three proof modes: `unbounded` (unbounded integers), `checked` (`--overflow`, proving 64-bit signed arithmetic & 64 MiB allocation bounds), and pure `(_ BitVec 64)` (`bv`, exact two's-complement wrapping, truncating `bvsdiv`/`bvsrem`, masked shifts, and `div_no_overflow`), selectable per CLI, MCP, `.trn.v.md` (`- Overflow:`), and monotonic `_plate.trn.v.md` ceilings. | **Live** |
| **3. Loop Termination `(decreases ...)` & Extremal Budget Stress** | Pure integer `(decreases <expr>)` clauses prove total loop termination in Z3 across loop bodies and `continue` in all three proof modes. During `terrane verify`, extremal boundary tuples are checked against `Given` domains so resource limits hold at worst-case scale. | **Live** |
| **4. Structured `bytes`/Algebraic Fuzzing & Quantified Slice Contracts** | Multi-variable deterministic corpus/mutation generators (`bytes`, `ascii`, `buf`, `int`) verify round-trip and differential `#### Fuzz` / `#### Property` rules (`decrypt(encrypt(s, k), k) == s`), complemented by contract-only `(forall <var> <lo> <hi> <body>)` Z3 slice postconditions backed by SMT-LIB2 Array theory. | **Live** |
| **5. 100% Self-Hosted Capability-Scoped Toolchain** | All **12 / 12** compiler/optimizer passes, all **4** target-isolated native machine-code backends (`x86_64_elf`, `arm64_elf`, `arm64_macho`, `x86_64_pe`), and all **5** capability-scoped CLI binaries (`terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`) are written and verified in Terrane itself—bootstrapping bit-for-bit (`Stage 1 == Stage 2`) from pinned releases with zero external host compiler. | **Live** |

## Self-Hosted Architecture (`12 / 12` Passes + 4 Native Backends)

All **12** compiler, optimizer, and verification passes live in `plates/compiler/.trn/`, are governed by `plates/compiler/_plate.trn.v.md`, and emit bit-exact `.wasm` seeds in `plates/compiler/.trn/bootstrap/` (**`475 KB` total**, **`100%` loops proved terminating**):

- **Core compiler & optimizer:** `sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `ir_opt`, `wasm_emit`
- **Spec, Plate & verification tooling:** `spec_parser`, `spec_values`, `spec_verify`, `plate_linker`, `orchestrator`, `doc_emit`
- **Direct native backends (`plates/native/`):** `x86_64_elf`, `arm64_elf`, `arm64_macho`, `x86_64_pe`
- **Capability-scoped binaries (`plates/tools/`):** `terrane` (thin router), `terrane-verify` (`smt`), `terrane-build` (native/Wasm/Component emitter), `terrane-net` (`http`/`net`), `terrane-mcp` (stdio JSON-RPC 2.0 oracle)

Verify bit-exact `Stage 1 == Stage 2` self-compilation and `.wasm` fixed-point convergence locally at any time:

```bash
./scripts/bootstrap-stage0.sh
```
