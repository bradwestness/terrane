# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Interactive browser playground upgrades (`terrane.westness.cc`):** Expose live `.trn.md` spec parsing (`spec_parser.wasm`), policy checks (`plate_linker.wasm`), 8-pass self-hosted verification (`orchestrator.wasm`), structured `async` execution (`async_hedged_fetch.trn`), and Mermaid diagram previews alongside live Z3-in-Wasm proofs.
2. **Tier 2 Async WASI Host Plates (`std/fs`, `std/net`, `std/http`, `std/db`) + `stream<T>` / `chan<T>`:** Thin, capability-gated `(eff async)` WIT plates over WASI 0.2/0.3 with host/path/table confinement (`http(api.stripe.com)`, `db(orders)`), backpressured `stream<T>` / bounded `chan<T>`, and virtualized DST mocks (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).
3. **Self-hosted structured `async` parity (`ir_checker.trn`, `smt_vcgen.trn`, `wasm_emit.trn`):** Extend the self-hosted compiler passes to check, generate SMT VCs for, and emit `(eff async)` + `scope`/`join`/`race` directly in Wasm so `examples/async_hedged_fetch.trn` compiles and verifies end-to-end through `terrane verify --self-hosted`.

## Next
- **OpenAPI 3.1 & JSON Schema export from `.trn.md` HTTP specs (`terrane openapi`):** Extend `terrane-spec` doc generation so capability-confined `std/http` service specs automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trn.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Native WASI Preview 3 Component Async ABI lowering:** Lower `(eff async)` functions, `future<T>`, and `stream<T>` directly onto WASI 0.3 Component Model async exports/imports alongside the deterministic virtual simulator.
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Standalone AOT native binary emitter & Path B native backend:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct x86-64/ARM64 backend (`compiler/native_emit.trn`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
