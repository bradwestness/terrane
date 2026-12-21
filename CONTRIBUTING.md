# Contributing to Terrane

Thank you for your interest in contributing to **Terrane**! See the full **[Contributing & Self-Hosting Guide](docs/Contributing-and-Self-Hosting.md)** for repository architecture, compiler-pass debugging, and `.wasm` seed refresh details.

## Workflow

1. Fork or branch off up-to-date `main` using a semantic prefix (`feat/<slug>`, `fix/<slug>`, `refactor/<slug>`, `chore/<slug>`, or `docs/<slug>`).
2. Terrane is 100% self-hosted in verified `.trn` Plates. Always follow the spec-first workflow: update `.trn.v.md` specifications before editing `.trn` implementations.
3. Add deterministic VerifiedMark examples, fuzz properties, or CLI integration tests in `scripts/test-native-cli.py` for new language, verifier, backend, CLI, or MCP behavior.
4. Run all local verification gates before opening a Pull Request:
   ```bash
   ./scripts/check-file-sizes.sh
   ./scripts/bootstrap-stage0.sh
   python3 scripts/test-native-cli.py --bin-dir .terrane/bootstrap/bin
   .terrane/bootstrap/bin/terrane lint plates --profile wasm
   .terrane/bootstrap/bin/terrane test plates
   ```
5. Update `CHANGELOG.md` (and `ROADMAP.md` if priorities change) in the same PR.
