# Roadmap

Forward-looking priorities for **Terrane** on the path to component-by-component self-hosting. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
- **Interactive Browser Playground & Landing Site (`site/` → `terrane.westness.cc`):** Client-side web playground running Terrane's self-hosted `.wasm` compiler components (`sexpr_lexer.wasm` + `sexpr_parser.wasm`) and verified example `.wasm` modules directly in the browser with zero backend.
- **Stage 1C — Self-hosted IR lowering & type/effect checker (`compiler/checker.trn` → `terrane-check.wasm`):** Lower flat S-expr AST nodes to canonical IR and check types, ownership modes, and capability effects in Terrane.
- **Fixed-layout structs & `memory.copy`:** Typed value `struct` definitions, growable arena buffers, and bulk memory copy for AST/IR passes.
- **Local multi-module `deps { ... }`:** Hash-pinned local package dependencies inside `.trnspec.md` / `.trnspec` with strict capability attenuation (`allow: [...]`) and cross-module Z3 contract verification.

## Next
- **Component-model package composition & OCI distribution:** Compose pre-verified `.trnspec` + `.wasm` Component packages (zero diamond-dependency conflicts, polyglot WIT interop) and fetch hash-pinned components from standard OCI registries (`ghcr.io` / `wkg`).
- **Stage 1 self-hosting — first Terrane-written compiler passes:**
  - Rewrite the S-expr lexer & canonical parser in Terrane (`terrane-parse.wasm`) and hot-swap it into the Rust host via the Wasm Component Model.
  - Rewrite the BLAKE3 / AST graph canonicalizer and type/effect checker in Terrane (`terrane-check.wasm`).
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.
- **Deterministic multi-seed simulator (`terrane sim`):** Built-in seeded property fuzzing and fault injection over virtualized WASI capabilities with minimal trace shrinking.

## Later
- **Stage 2 → Stage 3 fixed-point self-hosting:** Rewrite the SMT VC generator (`terrane-smt.wasm`) and Wasm binary emitter (`terrane-emit.wasm`) in Terrane; compile Stage 2 → Stage 3 and verify `sha256(stage2.wasm) == sha256(stage3.wasm)`.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
