# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pillar 5 — Retire remaining `terrane-spec` scenario/Mermaid/constant orchestration & consolidate Wasmtime host bridges (`17,544` Stage-0 Rust lines across `63` files):** With `terrane-ir` down to `1,164` lines, `terrane doc` running 100% self-hosted (`spec_parser.wasm → plate_linker.wasm → doc_emit.wasm`), and contract/table/`Simulate`/`State Machine` parsing self-hosted in `spec_values.wasm`, tackle the final non-host-kernel logic in `terrane-spec`:
   - Move `## Constants` substitution (`markdown_cases.rs`), FSM/Sequence/Topology verification planning (`mermaid_verify*.rs`), and algebraic property evaluation (`property_exec.rs`) into self-hosted Terrane so `terrane-spec` reduces to a thin Wasmtime `run_wasm_typed` + filesystem discovery harness.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
