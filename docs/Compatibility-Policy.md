# Compatibility & Support Policy

This document describes Terrane's current maturity level, supported release platforms, stability
guarantees, and security boundaries.

## Pre-1.0 Experimental Status

Terrane (`0.x`) is **experimental** and under active development.

- **No stability guarantee before `1.0.0`:** `.trn` IR syntax, VerifiedMark profile extensions,
  CLI flags, `std/` / `ext/` module APIs, and cache formats may change between `0.x` minor
  releases. Notable changes are recorded in [CHANGELOG.md](https://github.com/bradwestness/terrane/blob/main/CHANGELOG.md).
- **Post-`1.0.0` commitment:** Once `1.0.0` is tagged (after verification soundness, spec
  strength, and security hardening milestones in [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md)
  are complete), Terrane will follow Semantic Versioning (`MAJOR.MINOR.PATCH`) for `.trn.v.md`
  semantics, `.trn` IR, CLI exit codes/JSON schemas, and `std/` public signatures.

## Supported Release Platforms

Pre-built native toolchains (each bundling the five toolchain binaries plus `plates/std/` and
`plates/ext/`) are published for four targets:

| Target Triple | Platform | Status |
| :--- | :--- | :--- |
| `x86_64-unknown-linux-gnu` | Linux x86-64 (glibc) | Published & CI-verified |
| `aarch64-unknown-linux-gnu` | Linux ARM64 (glibc) | Published & CI-verified |
| `aarch64-apple-darwin` | macOS Apple Silicon (ARM64) | Published |
| `x86_64-pc-windows-msvc` | Windows x86-64 | Published & CI-verified |

**Not currently published:**
- Intel macOS (`x86_64-apple-darwin`)
- Windows ARM64 (`aarch64-pc-windows-msvc`)

Both `install.sh` and `install.ps1` fail immediately with an explicit error on unsupported
architectures rather than requesting a non-existent archive or installing the wrong binary.

## Release Bundle Layout

Every release archive (`terrane-native-<triple>.tar.gz` or `.zip`) ships:

- `terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp` (`.exe` on Windows)
- `plates/std/` and `plates/ext/` (discovered automatically relative to the installed binary from
  any working directory, with local workspace `plates/` and `.terrane/vendor/plates/` taking
  precedence)

## Verification & Cryptography Boundaries

- **Trusted Computing Base (TCB):** `terrane verify` mechanically checks types, capability
  confinement, ownership/aliasing, arithmetic bounds/overflow, loop/recursion termination,
  declared contracts, executable example tables, fuzz properties, and resource ceilings. The
  compiler passes, native AOT backends, Wasm runtime, and Z3 solver are part of the TCB and are
  validated by conformance, differential (Wasm vs. native), and end-to-end test suites rather than
  mechanically proved themselves.
- **Spec strength:** Verification is only as strong as the contracts and examples written in
  `.trn.v.md`. Hardening spec vacuity detection (stub/mutation checks) is tracked in Phase 4 of
  [ROADMAP.md](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md).
- **Experimental cryptography:** Pure-Terrane cryptography in `std/crypto` and TLS 1.3 in
  `ext/tls` have **not** undergone an independent external security audit (and `ext/tls` does not
  perform CRL/OCSP certificate revocation checks). Treat them as experimental until audited.
