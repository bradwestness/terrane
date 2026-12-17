# Roadmap

Forward-looking priorities for **Terrane** on the path to **zero-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pit-of-Success Language Ergonomics & Structural Complexity Guardrails (Pure `.trn`, Zero New Rust):** Steer agents toward small, composable, Z3-friendly modules on the first try before continuing the Rust burn-down:
   - **Multi-File Private `.trn/<mod>/*.trn` Backing & Context-Struct `mut` Field Passing:** Allow one public `<mod>.trn.v.md` spec to be implemented across multiple private `.trn/<mod>/*.trn` files (preventing spec bloat when decomposing), and allow passing `(get ctx field)` directly to `mut` callees so 20+ parameter helper signatures collapse into clean typed `(struct Ctx ...)` records.
   - **Flat Multi-Way Dispatch (`(switch expr (case K ...) (default ...))`):** Lower dense integer-tag dispatch to Wasm `br_table` and disjoint single-level Z3 guards across `ir_checker`, `smt_vcgen`, `ir_opt`, and `wasm_emit`.
   - **Compiler-Enforced Complexity & Proof-Cost Guards (`compiler/ir_checker`, `_plate.trn.v.md` `## Limits`):** Enforce monotonic default ceilings (`max_fn_params <= 8`, `max_fn_branches <= 30`, `max_loop_depth <= 3`, `max_fn_lines <= 150`, `max_file_lines <= 600` with ratcheted legacy ceilings in `plates/{compiler,cli}/_plate.trn.v.md`) plus per-function Z3 proof telemetry (`obligations`, `smt_vcgen` pool %, slowest query ms).
2. **Stage-0 Rust Burn-Down (25.06k -> ~4k LOC, Pure `.trn` Self-Hosting):** Stop expanding `crates/terrane/` (enforced by the ratcheting `scripts/rust-loc-budget.txt` gate) and migrate all remaining non-kernel Rust into verified `.trn` Plates:
   - **Scenario, Mermaid, Property, Contract Verification & Test Runner -> `plates/cli/spec/`** (retires ~6k remaining lines across `spec/` and `wasm/self_host_*.rs`).
   - **End-to-End CLI & MCP Pipeline inside `plates/cli/`** (retires ~8k–9k lines across `cli/`, `ir/`, and `wasm/self_host_*.rs`, leaving only the minimal Wasmtime + capability syscall kernel).
   - **Remaining OCI Registry Client Protocol -> `plates/cli/oci/`** (retires remaining `spec/oci.rs` & `oci_http.rs` manifest/upload protocol orchestration).
3. **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (0 lines of Rust).

## Next
- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Once the Rust host is retired (or via pure-Terrane WASI glue), execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later
- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities in pure Terrane once the core burn-down and native self-hosting are complete.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
