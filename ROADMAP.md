# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **General typed Wasm host bridge (`run_wasm_typed`) & rich `.trnspec.md` `### Examples` tables:** Support arbitrary combinations of `i64`/`i32`/`bool`/`bytes` strings (`"..."`)/`buf` arrays (`[1, 2, 3]`)/unit & payload `enum` values (`Pending`, `Applied(Authorized)`, `Ok(7)`)/`struct` records/`unit` in quote- and escape-aware Markdown tables, plus optional `seed` and `stdout` columns for deterministic side-effectful specs — upgrading `examples/*`, `std/*`, and `compiler/sexpr_lexer` specs to full behavioral coverage.
2. **Multi-line `### Case` / `@file(...)` fixtures & spec `## Constants`:** Allow `.trnspec.md` specs to declare shared spec constants (usable in both contracts and examples) and multi-line fenced or file-backed test fixtures, closing the behavioral spec gap for `compiler/ir_checker`, `compiler/smt_vcgen`, and `compiler/wasm_emit`.
3. **Terrane-native deterministic simulator & DST World (`std/sim/world` + `### Simulate`):** Build the virtualized world-state simulator, fault injection (latency jitter, drops, 503s, timeouts), multi-seed invariant sweeps, and one-seed replay directly in Terrane itself (`std/sim/world.trn`), wired into `.trnspec.md` `### Simulate` clauses for higher-level business logic.
4. **Self-hosted `.trnspec.md` parser & Plate linker (`compiler/spec_parser.trn`):** Move `.trnspec.md` parsing, policy checks, and Plate linking from Stage-0 Rust into Z3-verified Terrane `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end.
5. **Structured WASI 0.3 `async` (`(eff async)` + `scope` / `join` / `race` / `stream<T>`):** Explicit async effect rows, lexically scoped concurrency (no detached tasks), and native lowering to WASI Preview 3 `future<T>`/`stream<T>` (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).

## Next
- **Tier 2 WASI Network & Storage Host Plates (`std/fs`, `std/net`, `std/http`, `std/db`):** Thin, capability-gated WIT plates over WASI 0.2/0.3 with host/path/table confinement (`http(api.stripe.com)`, `db(orders)`) and virtualized DST mocks.
- **Plate Component-model composition & OCI distribution:** Compose pre-verified `.trnspec.md` + `.wasm` Component plates (zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned plates from standard OCI registries (`ghcr.io` / `wkg`).
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Full self-hosted compiler & verifier (zero Rust compiler in the loop):** Self-host the `.trnspec.md` parser/verifier and orchestrator as `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end inside any Wasm host.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
