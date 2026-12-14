# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Executable Mermaid `sequenceDiagram` & `flowchart` verification:** Extend `.trnspec.md` Mermaid support beyond `stateDiagram-v2` FSMs to `sequenceDiagram` multi-step DST interaction traces (pairing with `std/sim/world`) and `flowchart` Plate capability/dependency topology checks.
2. **Structured WASI 0.3 `async` (`(eff async)` + `scope` / `join` / `race` / `stream<T>`):** Explicit async effect rows, lexically scoped concurrency (no detached tasks), and native lowering to WASI Preview 3 `future<T>`/`stream<T>` (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).
3. **Self-hosted end-to-end verify/compile orchestrator (`compiler/orchestrator.trn`):** Compose all 7 self-hosted Wasm passes (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`) into a single self-contained WASI CLI/MCP orchestrator (completing **Path A** zero-Rust self-hosting).

## Next
- **Tier 2 WASI Network & Storage Host Plates (`std/fs`, `std/net`, `std/http`, `std/db`):** Thin, capability-gated WIT plates over WASI 0.2/0.3 with host/path/table confinement (`http(api.stripe.com)`, `db(orders)`) and virtualized DST mocks.
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trnspec.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Full self-hosted compiler & verifier (zero Rust compiler in the loop):** Self-host the `.trnspec.md` parser/verifier and orchestrator as `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end inside any Wasm host.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
