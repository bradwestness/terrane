# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Self-hosted end-to-end verify/compile orchestrator (`compiler/orchestrator.trn`):** Compose all 7 self-hosted Wasm passes (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`) into a single self-contained WASI CLI/MCP orchestrator (completing **Path A** zero-Rust self-hosting).
2. **Interactive browser playground upgrades (`terrane.westness.cc`):** Expose live `.trnspec.md` spec parsing (`spec_parser.wasm`), policy checks (`plate_linker.wasm`), structured `async` execution (`async_hedged_fetch.trn`), and Mermaid diagram previews alongside live Z3-in-Wasm proofs.
3. **Tier 2 Async WASI Host Plates (`std/fs`, `std/net`, `std/http`, `std/db`) + `stream<T>` / `chan<T>`:** Thin, capability-gated `(eff async)` WIT plates over WASI 0.2/0.3 with host/path/table confinement (`http(api.stripe.com)`, `db(orders)`), backpressured `stream<T>` / bounded `chan<T>`, and virtualized DST mocks (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).

## Next
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trnspec.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Native WASI Preview 3 Component Async ABI lowering:** Lower `(eff async)` functions, `future<T>`, and `stream<T>` directly onto WASI 0.3 Component Model async exports/imports alongside the deterministic virtual simulator.
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Full self-hosted compiler & verifier (zero Rust compiler in the loop):** Self-host the `.trnspec.md` parser/verifier and orchestrator as `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end inside any Wasm host.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
