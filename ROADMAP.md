# Roadmap — Path to 1.0

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

The goal for **Terrane 1.0** is a production-ready, zero-dependency general-purpose systems & web language capable of running real long-lived services end-to-end with verified memory safety, native TLS 1.3, modern RPC/web protocols, external database drivers, and production crash/telemetry visibility.

## Now — 1.0 Persistence, Ergonomics & Package Lockfiles

1. **Networked Database & Cache Drivers (`ext/postgres`, `ext/redis`, `ext/sqlite` migrations):**
   - `plates/ext/postgres/`: Native PostgreSQL v3 wire protocol over TCP/TLS (`SCRAM-SHA-256`, parameterized extended queries, transactions, connection pooling, schema migrations).
   - `plates/ext/redis/`: Native RESP3 client over TCP/TLS (commands, pipelining, pub/sub, connection pooling for distributed sessions, caches, and rate limiting).
   - `plates/ext/sqlite/`: Built-in schema migration runner, WAL + `busy_timeout` defaults, and read-pool/single-writer helpers for single-node production apps.

## Next — 1.0 Standard Time/Regex, Supervision & Lockfiles

2. **DateTime, Linear-Time Regex & Background Worker Supervision:**
   - `std/time`: RFC 3339 / ISO-8601 parsing & formatting, calendar arithmetic, and UTC/IANA offset handling.
   - `std/text`: Z3-bounded linear-time NFA regex engine (`ReDoS`-impossible by construction) and URL/query/form codecs.
   - `ext/host`: In-process supervised background workers, periodic cron/interval jobs, structured cancellation tokens, and bounded concurrency with graceful `SIGTERM` drain.
3. **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.

## Later — Post-1.0 Ergonomics, Tooling & Performance

- **Numeric Language Ergonomics:** Full native `f64` math intrinsics and fixed-point `Decimal` types for finance/analytics.
- **IDE & Human Review Tooling (`terrane lsp`):** Thin Language Server Protocol frontend over the compiler oracle providing live diagnostics, VerifiedMark contract hover, and go-to-definition for `.trn.v.md`, `.trn`, and Pave `views/*.html`.
- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
- **Compile-Time Browser Wasm Bundling & Bidirectional JS Interop (`dom` capability, `ext/browser`, Pave `client/` + `@wasm`):** Allow Plates to write browser-targeted Terrane Wasm modules with a `dom` capability and bidirectional JS ↔ Terrane interop (calling JS functions from Terrane and invoking Terrane closures from JS via `__indirect_function_table`), auto-bundled and fingerprinted in Pave views via `@wasm(...)` with a dedicated bidirectional JS interop demo.
