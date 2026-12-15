# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Mechanical verification pillars (making LLM review loops obsolete):**
   - **Bit-vector & overflow proof mode (`(_ BitVec 64)`):** Close the Z3 mathematical-`Int` vs Wasm 64-bit wrapping-`i64` gap by proving arithmetic and allocation overflow freedom statically.
   - **Loop termination `(decreases ...)` & extremal boundary fuel stress:** Prove loop termination in Z3 and auto-synthesize worst-case boundary inputs from `(req ...)` bounds during `terrane verify` to enforce `Fuel`/`Memory` limits at scale.
   - **Structured `bytes`/`struct`/`enum` fuzzing, relational `.trn.md` properties & quantified slice contracts:** Extend `.trn.md` beyond single-`i64` fuzzing to corpus/mutation byte fuzzing, round-trip/differential `#### Property` rules (`parse(format(x)) == Ok(x)`), and `forall` Z3 slice postconditions.
2. **Shrink remaining Stage-0 Rust verification & workspace/Plate orchestration (`crates/*/src/*.rs`, `18,613` lines remaining with all `10 / 10` compiler, docgen & value/oracle passes live defaults):** Once the mechanical verification pillars are live, retire the duplicate Rust `.trn.md` second-pass scanner (`markdown.rs` + `markdown_state.rs` onto `spec_parser.wasm`), self-host cross-plate IR rewriting & callee collection (`linker_rewrite.rs` + `linker_callees.rs` onto `plate_linker.wasm`), and leverage shipped `std/fs` (`SimFs`), `std/http` (`SimHttp`), `std/db` (`SimDb`), `std/async` (`SimChan`), and `std/net` (`SimNet`) host plates to move workspace/Plate orchestration onto self-hosted `.wasm` passes so only the thin Wasmtime + Z3 host kernel remains in Rust.
3. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
