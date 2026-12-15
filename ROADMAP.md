# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Tier 2 Async WASI Host Plates (`std/http`, `std/db`, `std/net`) + `stream<T>` / `chan<T>`:** Building on shipped `std/fs` (`SimFs`), expand capability masks and add scoped `(eff async)` WIT plates with host/table confinement (`http(api.stripe.com)`, `db(orders)`), backpressured `stream<T>` / bounded `chan<T>`, and virtualized DST mocks (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).
2. **Shrink remaining Stage-0 Rust verification & CLI orchestration (`crates/*/src/*.rs` now `17.9K` lines with all `8 / 8` compiler passes live defaults):** Leverage `std/fs` + WASI host plates to move workspace/Plate orchestration, docgen (`terrane doc`), and remaining inline `.trn.md` verification glue onto self-hosted `.wasm` passes so only the thin Wasmtime + Z3 host kernel remains in Rust.

## Next
- **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Native WASI Preview 3 Component Async ABI lowering:** Lower `(eff async)` functions, `future<T>`, and `stream<T>` directly onto WASI 0.3 Component Model async exports/imports alongside the deterministic virtual simulator.
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
