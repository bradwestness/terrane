# Roadmap

Forward-looking priorities for **Terrane** on the path to **zero-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Stage-0 Rust Burn-Down (19.37k -> ~4k LOC, Pure `.trn` Self-Hosting):** Stop expanding `crates/terrane/` (enforced by the ratcheting `scripts/rust-loc-budget.txt` gate) and migrate all remaining non-kernel Rust into verified `.trn` Plates:
   - **Remaining Spec Verification & Test Runner Orchestration -> `plates/cli/`** (retires remaining glue in `spec/{verify,markdown,test_runner,plate}.rs` and `wasm/self_host_*.rs`; direct-TLV batch scenario execution, `@file(...)` confined-FS fixture loading, `## Tests` auto-execution, policy-chain/ancestor composition, `_plate.trn.v.md` manifest parsing, test discovery, lint, OpenAPI, WIT, HTTP route dispatch, and checker diagnostic formatting already live in `plates/cli/`).
   - **End-to-End CLI & MCP Pipeline inside `plates/cli/`** (retires ~8k–9k lines across `cli/`, `ir/`, and `wasm/self_host_*.rs`, leaving only the minimal Wasmtime + capability syscall kernel).
   - **Remaining OCI Registry Transport -> `plates/cli/oci/`** (manifest/config/Bearer codecs already live in `plates/cli/oci/manifest`; remaining `spec/oci.rs` & `oci_http.rs` blob upload/pull orchestration moves once `cli` gains capability-confined HTTP client transport).
2. **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (0 lines of Rust).

## Next
- **Compiler & `cli/main` Monorepo Scaling:** Compact `sexpr_lexer`/`sexpr_parser` token/AST record layouts (or compile `cli/*` plates separately rather than linking all 1,200+ functions into one `17 MB+` AST / `31 MB+` token stream), and split `plates/compiler/.trn/smt_vcgen.trn` (`5,174 / 5,200` lines) into private `.trn/smt_vcgen/*.trn` fragments when its next nontrivial change lands.
- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Once the Rust host is retired (or via pure-Terrane WASI glue), execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later
- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities in pure Terrane once the core burn-down and native self-hosting are complete.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
