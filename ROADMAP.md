# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, mechanical zero-review-loop verification, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pillar 5 — Retire `terrane-ir`'s Stage-0 Rust AST, parser, and printer (`~2,400` Rust lines) & remaining `terrane-spec` orchestration (`11 / 11` self-hosted passes live):** With `compiler/spec_verify.wasm` (`1,476/1,476` Z3 proofs) retiring `req_bounds`, `property_gen`, `property_parse`, `verify_contracts`, and `subst_vars` (`-907` lines in `terrane-spec`), switch remaining `terrane-spec` callers (`linker`, `scenarios`, `simulate`, `mermaid_verify`, `docgen_tlv`) to raw `.trn` bytes + `sexpr_parser.wasm` metadata so `crates/terrane-ir/src/{parser,expr_parser,parser_util,printer,ast,ops}.rs` can be retired completely, leaving only the thin Wasmtime + Z3 + CLI/MCP host kernel in Rust.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition, typed WIT ABI & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (replacing custom host binary TLV decoders with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
