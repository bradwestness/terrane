# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pillar 5 — Shrink remaining Stage-0 Rust verification & workspace/Plate orchestration (`crates/*/src/*.rs` with all `10 / 10` compiler, docgen & value/oracle passes live defaults):** With Pillars 1–4 live, resume retiring Stage-0 Rust glue onto self-hosted `.wasm` passes: eliminate the duplicate Rust `.trn.md` second-pass scanner (`markdown.rs` + `markdown_state.rs` onto `spec_parser.wasm`), self-host cross-plate IR rewriting & callee collection (`linker_rewrite.rs` + `linker_callees.rs` onto `plate_linker.wasm`), and move workspace/Plate orchestration onto self-hosted `.wasm` passes (leveraging `std/fs`, `std/http`, `std/db`, `std/async`, `std/net`) so only the thin Wasmtime + Z3 host kernel remains in Rust.
2. **Dogfood Pillars 1–4 across `std/` and `compiler/` specs:** Add `(decreases ...)` termination proofs, `- Overflow: checked | bv64` ceilings, `(forall ...)` slice postconditions, and `#### Property` round-trip/differential tests to `std/core`, `std/alloc`, and `compiler/` modules to strengthen self-hosted compiler guarantees even further.
3. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
