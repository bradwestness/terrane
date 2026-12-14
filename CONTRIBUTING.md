# Contributing to Terrane

Thank you for your interest in contributing to **Terrane**!

## Workflow

1. Fork or branch off up-to-date `main` using a semantic prefix (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, or `docs/<slug>`).
2. Keep every Rust source file under 500 lines (`./scripts/check-file-sizes.sh`) and free of `unsafe` code.
3. Add deterministic unit or integration tests for new IR constructs, checker rules, SMT encodings, Wasm codegen, or MCP tools.
4. Run all local verification gates before opening a Pull Request:
   ```bash
   ./scripts/check-file-sizes.sh
   cargo fmt --check
   cargo clippy --workspace --all-targets -- -D warnings
   RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --lib
   cargo test --workspace
   ```
5. Update `CHANGELOG.md` (and `ROADMAP.md` if priorities change) in the same PR.
