# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

All **Terrane 1.0** production readiness milestones (verified memory safety, native TLS 1.3, HTTP/2 + gRPC, PostgreSQL/Redis/SQLite drivers, datetime/regex/URL/cron/worker supervision, browser Wasm/PWA/device hooks, and BLAKE3-pinned external Plate & Component lockfiles) are now shipped!

## Now — Post-1.0 Ergonomics, Tooling & Performance

1. **Numeric Language Ergonomics:** Full native `f64` math intrinsics and fixed-point `Decimal` types for finance/analytics.
2. **IDE & Human Review Tooling (`terrane lsp`):** Thin Language Server Protocol frontend over the compiler oracle providing live diagnostics, VerifiedMark contract hover, and go-to-definition for `.trn.v.md`, `.trn`, and Pave `views/*.html`.

## Next — Agentic Training & Build Scale

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
- **Compile-Time Browser Wasm Bundling (`client/` + `@wasm`):** Allow Plates to declare `client/<name>.trn.v.md` browser-targeted modules that are auto-compiled, content-fingerprinted, and injected via `@wasm(...)` in Pave views alongside `ext/browser`.
