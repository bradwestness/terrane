# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

Terrane is currently **experimental**. New feature work is paused while we execute a five-phase verification soundness, security, spec-strength, and performance hardening sequence based on an independent adversarial audit.

## Now — Phase 1: Make a Green `verify` Trustworthy (Fail-Closed & Zero Silent Skips)

1. **Multi-form `(do ...)` & unhandled form rejection:** Check, VC-generate, and emit every child of `(do ...)` across `ir_checker`, `smt_vcgen`, and `wasm_emit`, and fail closed on any unhandled form or extra argument (closes the `Only: pure` sandbox bypass, contract bypass, and Wasm/native divergence).
2. **Exact-count rule (no silent drops):** Fail `verify` unless `declared_examples == executed_examples` (remove silent skips in `28_scenarios_run.trn`) and `generated_obligations == proved_obligations` (remove the silent `4,096` / `2,048` obligation caps in `22_smt_batch.trn` / `terrane prove` or fail closed on truncation).
3. **Directory-independent Plate policy & real resource ceilings:** Discover ancestor `_plate.trn.v.md` from the spec file's path rather than CWD; enforce declared `Memory` and `Fuel` limits (or fail closed when unsupported).
4. **Honest `verify` reporting & diagnostics:** Distinguish uncontracted specs (`0/0 proofs`) from verified specs, and print full error messages, file/line locations, and Z3 counterexamples in directory-mode `verify`.
5. **Full-repo `terrane verify` in CI:** Fix all currently failing specs and run `terrane verify` on every Plate in CI.

## Now — Phase 2: Close Verifier Soundness Holes & Lock Them Closed

1. **Hardware-accurate SMT arithmetic:** Model `div`/`rem` as truncating-toward-zero (matching Wasm/native hardware rather than Euclidean `div`/`mod`) and mask `shl`/`shr`/`shr_u` shift counts `mod 64`.
2. **Linear aliasing, arena escape & UAF in the type checker:** Make `let` on buffers/structs a move or tracked borrow, reject overlapping mutable struct-field aliases, block arena buffers from escaping via structs, and track `mem.free_*` / use-after-free across helpers.
3. **Concurrency, closure & loop-mutation soundness:** Type-check `thread.spawn` arguments and restrict cross-thread sharing to atomics/immutable data; enforce closure preconditions and invalidate captured mutable state on closure calls; invalidate/reject mutating calls nested inside loop expressions.
4. **Verified recursion termination (VerifiedMark §6.4):** Require a verified `(decreases ...)` measure on recursive functions so non-terminating recursion cannot vacuously prove contradictions.
5. **Must-reject Wasm conformance corpus, verify-by-default & differential oracle:** Add a permanent `conformance/profile-invalid/` must-reject corpus covering every soundness hole, verify by default in `terrane build --native` / `terrane run` (explicit `--no-verify` opt-out), and add a Wasm-vs-native differential test harness.

## Now — Phase 3: Security, Memory Safety & Distribution Fixes

1. **HTTP/1.1 parser & server hardening:** Reject whitespace before header `:` (request smuggling), properly handle/consume chunked bodies & extensions, require `Host`, drain >64 pipelined requests per read without stalling, fix the 2B-wakeup worker exit and stale `Date` header, and fuzz the fast parser against the strict parser.
2. **Native memory & crash safety:** Enforce the 256 MiB per-thread arena ceiling on every allocation (clean fatal error / guard page instead of cross-thread corruption) and print function-name diagnostics on native crashes / stack overflow.
3. **TLS 1.3 interop & crypto hardening:** Add P-384 + SHA-384 so real-world TLS hosts succeed, return explicit TLS failure reasons, replace secret-indexed AES lookup tables with a constant-time implementation, add Wycheproof test vectors (positive & must-reject), and mark built-in crypto experimental until audited.
4. **Release packaging, docs & CI polish:** Bundle `plates/std/` and `plates/ext/` in release archives + add a clean-room CI install test; fix the broken GitHub Pages site-publish workflow; make `terrane init`'s generated CI workflow install Terrane; align `install.sh` supported platforms; reconcile README/ROADMAP maturity claims and publish a compatibility policy.

## Next — Phase 4: Harden VerifiedMark Spec Strength

1. **Built-in stub/vacuity check in `terrane verify`:** Automatically test trivial return stubs (`true`/`false`/`0`/`""`) against changed exports (starting with a ratcheting baseline for existing `std`/`ext` survivors, and immediately tightening critical security functions: TLS `CertificateVerify`, `ed25519_verify`, RSA verification, and `sort_i64`).
2. **No silent prose & balanced `bool` coverage:** Require every public export to carry a contract, executable example, fuzz property, or explicit `- Unchecked: \`reason\`` (ratcheting down in CI); require both `true` and `false` evidence for `bool` exports.
3. **Richer contract primitives & nightly mutation testing:** Add `permutation(a, b)`, `count`, and `exists` to VerifiedMark/SMT and enable VerifiedMark §12 full mutation testing nightly.

## Next — Phase 5: Native Performance & Credible Benchmarks

1. **Land & port the 3-part prototype optimization patch (Z3-verified & cross-arch):** Fix `15_regalloc.trn` pre-loop scan order, add wide word loads/stores to `copy_bytes`/`alloc_zero` (ARM64 + x86-64), and switch `wasm_aot` `br_table` dispatch to binary search / real jump tables (ARM64 + x86-64).
2. **Compiler codegen improvements:** Run `ir_opt` on native builds and expand the register allocator beyond 3 (x86-64) / 6 (ARM64) pinned registers.
3. **HTTP, I/O & storage throughput:** Fix macOS multi-core connection balancing (`SO_REUSEPORT`), rework `--uring` (provided buffers, multishot recv, registered files, zero extra copies), pre-render static response headers + single-pass/SIMD header parsing, replace full-file reload/rewrite in file-backed SQLite with positional page I/O, and make `ext/postgres` non-blocking & pipelined.
4. **Benchmark hygiene:** Update the harness to separate-core `wrk` with microsecond latency and relabel results as TFB-inspired embedded-SQLite loopback (TechEmpower FrameworkBenchmarks was archived in March 2026).

## Later — Agentic Training, Build Scale & Ecosystem

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
- **Compile-Time Browser Wasm Bundling (`client/` + `@wasm`):** Allow Plates to declare `client/<name>.trn.v.md` browser-targeted modules that are auto-compiled, content-fingerprinted, and injected via `@wasm(...)` in Pave views alongside `ext/browser`.
- **Longer-Term Language & Ecosystem Gaps:** Generics/traits, C FFI, unsigned integer types, debugger/profiler/coverage tooling, and a package registry.
