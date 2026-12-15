# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pillar 5 — Retire remaining `terrane-spec` Stage-0 Rust hydration, docgen TLV, and scenario/Mermaid planning (`~3,000+` Rust lines):** With `terrane-ir` down to `1,164` lines (metadata + canonical `SExpr` + BLAKE3 graph) and all `11 / 11` passes self-hosted (`17,861` Stage-0 Rust lines remaining), eliminate Rust re-serialization and orchestration in `terrane-spec`:
   - Feed `spec_parser.wasm` output directly into `doc_emit.wasm` (retiring `docgen_tlv.rs`, `458` lines).
   - Move `## Constants` substitution, `### Case` / table hydration, and FSM / Sequence / Topology / Property verification planning into self-hosted Terrane so Stage-0 Rust in `terrane-spec` shrinks to a thin Wasmtime `run_wasm_typed` + filesystem discovery runner.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
