# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pillar 5 — Shrink remaining Stage-0 Rust verification & workspace/Plate orchestration (`crates/*/src/*.rs` with all `10 / 10` compiler, docgen & value/oracle passes live defaults):** With Pillars 1–4 live and dogfooded across all `20/20` `std/` modules (`855/855` Z3 proofs) and all `10/10` self-hosted `compiler/` passes (`7,977/7,977` Z3 proofs, `392/392` loops proved terminating), move remaining Stage-0 Rust verification & AST orchestration (`terrane-spec` extremal-bounds / property / scenario verification and `terrane-ir` AST/parser/printer) onto self-hosted `.wasm` passes in cohesive architectural chunks so only the thin Wasmtime + Z3 + CLI/MCP host kernel remains in Rust.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
