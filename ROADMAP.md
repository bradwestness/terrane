# Roadmap

Forward-looking priorities for **Terrane** on the path to **zero-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Stage-0 Rust Burn-Down (15.99k LOC / 54 files -> 0 LOC, Pure `.trn` Self-Hosting):** Stop expanding `crates/terrane/` (enforced by the ratcheting `scripts/rust-loc-budget.txt` gate; down from `23,809` LOC / `105` files) and migrate remaining non-kernel Rust host bridges into verified `.trn` Plates:
   - **Remaining Spec Verification, CLI & MCP Bridges -> `plates/cli/`** (compiler passes, OCI v1.1 push/pull/Bearer registry client, direct-TLV batch scenario runner, `@file(...)` confined-FS fixtures, policy-chain composition, `_plate.trn.v.md` manifest parser, test discovery, lint, OpenAPI, WIT, HTTP route dispatch, and CLI report/diagnostic formatters already live in `plates/cli/`).
2. **Zero-Rust Native Self-Hosting (`plates/native/` + `plates/terrane_native/`):** Standalone zero-Rust `terrane-native` (`terrane build plates/terrane_native --native`, ~1.4 MB ARM64 Mach-O / Linux x86-64 ELF64) already runs `--help`/`--version`, `lex`, `parse`, `check`, `prove` (direct-kernel POSIX `smt.z3`), recursive `lint` (180 specs via direct-kernel `fs.list`), single-spec & recursive directory `verify` (with `Overflow: checked|bv` and cross-plate dependency linking), `emit` (`.wasm` + `--native`), `build <plate> [--native]` (multi-module Plate linking), and `mcp` (JSON-RPC 2.0 stdio server including `terrane_verify_file`) — and **self-rebuilds itself bit-for-bit (`Stage 1 == Stage 2`, zero Rust/libc/Wasmtime)** on bare metal (`3,366/3,366` Z3 proofs). Also includes bare-metal `wit`, `openapi`, `doc`, `plate inspect`, `plate verify`, `std list`, `init`, and MCP `terrane_std_catalog`. Next: add bare-metal `bootstrap --check` and `test` runner to `plates/terrane_native/` as we burn the remaining Stage-0 Rust host kernel toward zero.

## Next
- **Compiler & `cli/main` Monorepo Scaling:** Compact `sexpr_lexer`/`sexpr_parser` token/AST record layouts (or compile `cli/*` plates separately rather than linking all 1,200+ functions into one `17 MB+` AST / `31 MB+` token stream). (`smt_vcgen` is now split into 5 fragments under `plates/compiler/.trn/smt_vcgen/`.)
- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Once the Rust host is retired (or via pure-Terrane WASI glue), execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later
- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities in pure Terrane once the core burn-down and native self-hosting are complete.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
