# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Shrink remaining Stage-0 Rust verification & workspace/Plate orchestration (`crates/*/src/*.rs`, `19,214` lines remaining with all `9 / 9` compiler & docgen passes live defaults):** Leverage shipped `std/fs` (`SimFs`), `std/http` (`SimHttp`), `std/db` (`SimDb`), `std/async` (`SimChan`), and `std/net` (`SimNet`) host plates to move workspace/Plate orchestration, inline `.trn.md` contract/scenario hydration, and remaining CLI glue onto self-hosted `.wasm` passes so only the thin Wasmtime + Z3 host kernel remains in Rust.
2. **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.

## Next
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
