# Roadmap

Forward-looking priorities for **Terrane** on the path to **zero-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Stage-0 Rust Burn-Down (31.4k -> ~4k LOC, Pure `.trn` Self-Hosting):** Stop expanding `crates/terrane/` (enforced by the ratcheting `scripts/rust-loc-budget.txt` gate) and migrate all remaining non-kernel Rust into verified `.trn` Plates:
   - **Component Model Emitter & Composer -> `plates/cli/component/`** (retires ~2.9k lines of `wasm/component_{abi,adapter,builder,caps,compose,emit,lift,lift_ret,wasm_ops}.rs`).
   - **OCI Distribution Spec v1.1 -> `plates/cli/oci/`** (retires ~1.7k lines of `spec/oci*.rs`).
   - **HTTP/1.1 Wire Framing -> `plates/std/http/`** (retires ~0.7k lines of `spec/http_wire.rs` & `http_server.rs` framing).
   - **Spec, Scenario, Mermaid, Property, Binding & Test Runner -> `plates/cli/spec/`** (retires ~8.5k lines across `spec/` and `wasm/self_host_*.rs`).
   - **End-to-End CLI & MCP Pipeline inside `plates/cli/`** (retires ~8.5k–9.5k lines across `cli/`, `ir/`, and `wasm/self_host_*.rs`, leaving only the minimal Wasmtime + capability syscall kernel).
2. **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (0 lines of Rust).

## Next
- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Once the Rust host is retired (or via pure-Terrane WASI glue), execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
