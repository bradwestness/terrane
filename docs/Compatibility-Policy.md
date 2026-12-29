# Compatibility, 1.0 Stability Guarantees & Intentional Non-Goals

This document defines Terrane's stability guarantees, automated 1.0 compatibility ratchet,
supported release platforms, intentional language/ecosystem non-goals, and verification/security
boundaries.

## 1.0 Stability Guarantees & SemVer Policy

Terrane is currently finalizing `1.0.0-rc.1` -> `1.0.0` (following Semantic Versioning `MAJOR.MINOR.PATCH`
once `1.0.0` is tagged). The frozen `1.0` compatibility surface is mechanically guarded on every PR by
`scripts/check-api-compat.py` against `.terrane/api-compat-1.0-baseline.json` (run inside
`./scripts/check-file-sizes.sh`):

| Surface | 1.0 Guarantee | Allowed in `1.x` Minor/Patch |
| :--- | :--- | :--- |
| **Core `.trn` SSA/ANF IR & opcodes** | Frozen syntax, core primitive types (`i64`, `f64`, `bool`, `bytes`, `buf`, `unit`, `struct`, `enum`, `fn_type`), ownership/arena rules, and Wasm-aligned arithmetic semantics | Strictly additive opcodes/intrinsics |
| **VerifiedMark `.trn.v.md` Binding (`1.0` over `0.5`)** | Frozen Terrane `1.0` binding over `verifiedmark-core/0.5` + `verifiedmark-wasm/0.5` + `verifiedmark-report/0.5`: all `27` top-level `##` sections (including `## App`, `## Assets`, `## Config`, `## Services`, `## Grpc`, `## GraphQL`, `## OData`, `## Wasm`, `## Guidance`), `15` capability keywords, `12` `## Limits` directives, contract syntax (`Given`, `Returns`, `forall`/`exists`/`count`/`permutation`, `- Unchecked:`), and Report JSON envelope (`"passed"`) | Additive sections, optional directives, and opt-in `verifiedmark-core/1.0` support |
| **Standard Library (`plates/std/**`)** | Frozen exported function signatures (`97` modules, `1,049` exports), exported `## Constants`, and least-privilege `## Permissions` ceilings (zero unconstrained `std/` modules) | New `std/` modules, new functions/constants, or tightened (narrower) permissions |
| **CLI Commands, Flags & Exit Codes** | Frozen command names/IDs (`35` commands), exit codes (`0` = ok, `1` = failure, `2` = CLI usage error), accepted flags (`86` flags, including `--plates-dir` / `TERRANE_PLATES_DIR`), supported `--target` triples, and top-level `--json` envelopes (`"ok": true` across non-VerifiedMark commands; `"passed"` for `verify`/`test`) | New commands, new flags, expanding an existing flag to additional commands, and additive JSON fields |
| **MCP Compiler Oracle (`terrane mcp`)** | Frozen JSON-RPC 2.0 tool names (`13` tools), existing parameter types/enums, and `required` parameter sets | New MCP tools, new optional parameters, and new enum values |
| **Extensions & FFI (`plates/ext/**`, `plates/ffi/**`)** | Tracked independently from `std/`; maintained under strict unidirectional layering (`std` and toolchain never depend on `ext`) with deprecation notices in `CHANGELOG.md` before breaking signature changes | Additive connectors, middleware, and platform shells |

## Intentional Non-Goals

Terrane deliberately avoids several features common in general-purpose ecosystems because they
undermine deterministic Z3 verification, single-file agent legibility, or zero-dependency
self-hosting:

1. **Monomorphic `.trn` IR (no hidden generics, typeclasses, or trait solver):** `.trn` is a
   canonical, unambiguous SSA/ANF intermediate representation designed for AI agents and SMT
   solvers—not a human-golfed syntax. Avoiding ad-hoc polymorphism keeps type checking, Z3
   translation, and AOT codegen fast, predictable, and free of hidden dispatch or monomorphization
   bloat.
2. **WebAssembly-aligned signed/unsigned integer operations:** Core integer registers are 64-bit
   (`i64`) with explicit signed/unsigned ops (`div`/`div_u`, `shr`/`shr_u`, `lt`/`lt_u`) and
   opt-in Z3 overflow verification (`Overflow: checked` or `bv`), matching WebAssembly's exact
   semantics so Wasm execution and all four native AOT backends agree bit-for-bit.
3. **No central package registry or bespoke package manager:** Terrane distributes Plates as
   content-addressed BLAKE3-pinned OCI artifacts (`terrane plate push` / `terrane fetch` /
   `terrane.lock`) using existing OCI v1.1 registries (`ghcr.io`, Docker Hub, private registries)
   rather than operating a custom central registry or mutable semver solver.
4. **Explicit capability ceilings (`## Permissions`) instead of ambient authority:** Modules cannot
   silently perform filesystem, network, clock, RNG, subprocess, or FFI I/O; every effect is
   declared in `.trn.v.md`, bounded by ancestor `_plate.trn.v.md` manifests, and enforced at
   compile time.
5. **No hidden garbage collector:** Memory uses deterministic bump/region arenas (`arena_scope`
   with lazy high-water-mark zeroing and explicit slabs) for predictable tail latency and
   straightforward aliasing/use-after-free checking.

## Supported Release Platforms

Pre-built native toolchains (each bundling all five capability-scoped toolchain binaries plus
`plates/std/`, `plates/ext/`, and `plates/ffi/`) are published and CI-verified on every PR for
four native targets:

| Target Triple | Platform | Status |
| :--- | :--- | :--- |
| `x86_64-unknown-linux-gnu` | Linux x86-64 (static zero-libc ELF64) | Published & CI-verified (`Stage 2 == Stage 3`) |
| `aarch64-unknown-linux-gnu` | Linux ARM64 (static zero-libc ELF64) | Published & CI-verified (`Stage 2 == Stage 3`) |
| `aarch64-apple-darwin` | macOS Apple Silicon (ad-hoc signed Mach-O ARM64) | Published & CI-verified (`Stage 2 == Stage 3`) |
| `x86_64-pc-windows-msvc` | Windows x86-64 (PE32+) | Published & CI-verified (`Stage 2 == Stage 3`) |

Cross-compilation targets built natively from any of the four hosts above:
- `android-arm64` / `android-x86_64` (16 KB page-aligned ELF64 `ET_DYN` JNI `.so`)
- `ios-arm64` (dual-slice `XCFramework` `ios-arm64` + `ios-arm64-simulator`, zero raw `svc #0x80`)
- `oci` / `oci-amd64` / `oci-arm64` / `oci-multi` (daemonless `FROM scratch` OCI / Docker tarballs)
- `llvm` (Z3-annotated opaque-pointer LLVM IR `.ll`)

**Not currently published as host toolchains:**
- Intel macOS (`x86_64-apple-darwin`)
- Windows ARM64 (`aarch64-pc-windows-msvc`)

Both `install.sh` and `install.ps1` fail immediately with an explicit error on unsupported host
architectures rather than requesting a non-existent archive or installing the wrong binary.

## Release Bundle Layout

Every release archive (`terrane-native-<triple>.tar.gz` or `.zip`) ships:

- `terrane`, `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp` (`.exe` on Windows)
- `plates/std/`, `plates/ext/`, and `plates/ffi/` — discovered automatically in priority order:
  1. Explicit `--plates-dir <dir>` / `--specs-dir <dir>` flag
  2. `TERRANE_PLATES_DIR` environment variable
  3. Local workspace `plates/` and `.terrane/vendor/plates/`
  4. Bundled `plates/` relative to the installed binary (supporting versioned `~/.terrane/` and
     Homebrew `share/terrane/plates` layouts)

## Verification & Cryptography Boundaries

- **Trusted Computing Base (TCB):** `terrane verify` mechanically checks types, capability
  confinement, ownership/aliasing, arithmetic bounds/overflow, loop/recursion termination,
  declared contracts, executable example tables, seeded fuzz properties, Mermaid FSMs, resource
  ceilings, and Stage 10 vacuity/stub checks (plus optional `--emit-proof` / `--check-proof`
  certificates and `--validate-opt` Alive2-style `QF_BV` optimizer validation). The compiler
  passes, native AOT backends, Wasm runtime, and Z3 solver are part of the TCB and are validated
  by conformance, differential (Wasm vs. native), fixed-point (`Stage 2 == Stage 3`), and
  end-to-end test suites rather than mechanically proved in a theorem prover.
- **Spec strength:** Verification is only as strong as the contracts and examples authored in
  `.trn.v.md`. VerifiedMark `0.5` spec-strength gates (blocking silent prose-only exports,
  unbalanced `bool` returns, and trivial stubs) are enforced by default, with remaining legacy
  entries ratcheted strictly downward in `.terrane/spec-strength-baseline.txt`.
- **Experimental cryptography:** Pure-Terrane cryptography in `std/crypto` and TLS 1.3 in
  `ext/tls` pass Wycheproof test vectors and interop suites, but have **not** undergone an
  independent external security audit (and `ext/tls` does not perform CRL/OCSP certificate
  revocation checks). Treat them as experimental for high-assurance production secrets until
  independently audited, or route TLS through a terminating reverse proxy / capability-gated
  OS FFI library where FIPS or audited TLS is required.

For the full **1.0 TCB & Security Threat Model**, continuous differential/parser fuzzing harness,
and SLSA release provenance verification commands, see [[Security & 1.0 TCB Threat Model|Security-and-Threat-Model]]
and [`SECURITY.md`](https://github.com/bradwestness/terrane/blob/main/SECURITY.md).
