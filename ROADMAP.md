# Roadmap

Forward-looking priorities for **Terrane** on the path to full self-hosting, verified standard libraries, and deterministic async systems. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
- **Tier 0 & Tier 1 Standard Library (`std/core` + `std/alloc`):** Pure zero-alloc primitives (`utf8`, `slice`, `fmt`, `hash`, `leb128`) and arena-backed containers (`vec`, `byte_buf`, `str_buf`, `map`) built on fixed-layout structs, `copy_bytes`, and growable arenas, governed by `specs/std/_policy.trnspec.md` ceilings (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).
- **Local multi-module `deps { ... }`:** Hash-pinned local package dependencies inside `.trnspec.md` / `.trnspec` with strict capability attenuation (`allow: [...]`) and cross-module Z3 contract verification.
- **Typed `enum` / tagged sum types & exhaustive `match`:** Fixed-layout discriminated unions with compile-time exhaustiveness checking and Z3 variant-payload narrowing for AST/IR and `Result<T, E>` error handling.

## Next
- **Component-model package composition & OCI distribution:** Compose pre-verified `.trnspec` + `.wasm` Component packages (zero diamond-dependency conflicts, polyglot WIT interop) and fetch hash-pinned components from standard OCI registries (`ghcr.io` / `wkg`).
- **Tier 2 WASI Host Libraries (`std/io`, `std/fs`, `std/net`, `std/http`, `std/time`):** Thin, capability-gated WIT wrappers over WASI 0.2/0.3 with strict directory policy confinement.
- **Structured WASI 0.3 `async` (`(eff async)` + `scope` / `join` / `race` / `stream<T>`):** Explicit async effect rows, lexically scoped concurrency (no detached tasks), and native lowering to WASI Preview 3 `future<T>`/`stream<T>` (see [Standard Library & Async](docs/Standard-Library-and-Async.md)).
- **Deterministic multi-seed simulator (`terrane sim`):** Zero-rewrite discrete-event simulator over virtualized `async`/`clock`/`rng`/`net`/`io` capabilities with seeded task interleaving, fault injection, and minimal single-seed trace replay.
- **Bit-vector & overflow proof mode:** Optional 64-bit signed/unsigned bit-vector (`(_ BitVec 64)`) SMT encoding alongside integer arithmetic to prove wrap/overflow freedom statically.

## Later
- **Full self-hosted compiler & verifier (zero Rust compiler in the loop):** Self-host the `.trnspec.md` parser/verifier and orchestrator as `.wasm` components so Terrane compiles, proves (via `z3.wasm`), and verifies itself end-to-end inside any Wasm host.
- **Standalone AOT native binary emitter:** Bundle AOT-compiled Wasm + minimal static native capability shims into zero-dependency ELF/Mach-O binaries, plus an optional direct Cranelift/LLVM native backend (`--emit=native`) for >4 GiB / SIMD workloads.
- **Grammar-constrained decoding & RL oracle harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
