# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
- **Deterministic multi-seed simulator & DST World clauses (`terrane sim` + `### Simulate`):** Virtualized world-state scenarios, fault injection (latency jitter, drops, 503s, timeouts), invariant checks across N seeds, and one-seed replay directly inside `.trnspec.md` specs for higher-level business logic.
- **Self-hosted `enum` & `match` parity:** Lower `(enum ...)`, `(make ...)`, `(is ...)`, `(tag ...)`, and exhaustive `(match ...)` across `compiler/ir_checker.trn`, `compiler/smt_vcgen.trn`, and `compiler/wasm_emit.trn` while preserving the bit-exact Stage 2 == Stage 3 bootstrap.
- **Structured WASI 0.3 `async` (`(eff async)` + `scope` / `join` / `race` / `stream<T>`):** Explicit async effect rows, lexically scoped concurrency (no detached tasks), and native lowering to WASI Preview 3 `future<T>`/`stream<T>` (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).

## Next
- **Tier 2 WASI Network & Storage Host Plates (`std/fs`, `std/net`, `std/http`, `std/db`):** Thin, capability-gated WIT plates over WASI 0.2/0.3 with host/path/table confinement (`http(api.stripe.com)`, `db(orders)`) and virtualized DST mocks.
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trnspec.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Full self-hosted compiler & verifier (zero Rust compiler in the loop):** Self-host the `.trnspec.md` parser/verifier and orchestrator as `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end inside any Wasm host.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
