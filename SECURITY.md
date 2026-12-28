# Security Policy & 1.0 TCB Threat Model

## Reporting a Vulnerability

If you discover a security vulnerability in **Terrane** (for example, a capability-confinement
escape, an SMT/type-checking soundness flaw, a Wasm-vs-native codegen miscompilation, a parser
crash/OOM on untrusted input, or command/path injection in the CLI, OCI, or MCP layer), please
do **not** open a public GitHub issue.

Report it privately via [GitHub Security Advisories](https://github.com/bradwestness/terrane/security/advisories/new) on `bradwestness/terrane` with:
- A clear description of the vulnerability and security impact
- A minimal `.trn` / `.trn.v.md` reproduction or malformed input payload
- Any suggested mitigation

We acknowledge reports promptly and coordinate a fix and advisory before public disclosure.

### Supported Versions

| Version | Security Support |
| :--- | :--- |
| `1.x` (once released) | Actively supported (latest `1.y.z`) |
| Latest `0.x` (`0.16.x`) | Actively supported during pre-1.0 stabilization |
| Older `0.x` releases | Upgrade to the latest release (`terrane upgrade`) |

---

## What `terrane verify` Mechanically Proves vs. Does Not

Terrane enforces **spec-first, capability-confined, SMT-checked compilation** by default
(`terrane build` and `terrane run` verify before emitting code unless `--no-verify` is explicitly
passed).

### Mechanically Enforced Guarantees

- **Capability & Effect Confinement (`## Permissions` & `## Dependencies`):** Every function's
  declared `(eff ...)` row and transitive callees are statically checked against its module
  `.trn.v.md` and every ancestor `_plate.trn.v.md` ceiling, plus per-dependency `(allow: ...)`
  attenuation. Pure modules (`Only: pure` / `Only: alloc`) cannot perform `fs`, `net`, `http`,
  `proc`, `clock`, `rand`, `db`, or `ffi` operations.
- **Memory & Ownership Safety (Safe Terrane IR):** Bounds-checked buffer/slice loads and stores
  (`0 <= idx < len(b)`), move/borrow/no-alias checking (`mv`/`ref`/`mut`), arena use-after-free
  prevention across `arena_scope`, and deterministic OOM guard aborts (zero silent heap
  corruption).
- **Arithmetic & Termination:** Non-zero `div`/`rem` denominators, opt-in signed overflow freedom
  (`Overflow: checked` or 64-bit `bv` bit-vector semantics), loop invariants and structural
  termination (`decreases`), and recursive termination measures.
- **Contracts, Examples, Fuzz & FSMs:** Z3 proofs of `Given`/`Returns`/`## Invariants` and
  bounded quantifiers (`forall`/`exists`/`count`/`permutation`), executable Markdown example tables,
  seeded property fuzzing, Mermaid `stateDiagram-v2` reachability/exhaustiveness, Wasm/Memory/Fuel
  and complexity ceilings, and VerifiedMark `0.5` Stage 10 vacuity/stub rejection.
- **Optional Independent Checks:** `--emit-proof` / `--check-proof` SMT proof certificates and
  `--validate-opt` Alive2-style `QF_BV` translation validation of `ir_opt` transformations.

### Explicitly Out of Scope (Not Proved by `terrane verify`)

- **Spec Completeness:** Z3 proves that `.trn` satisfies what `.trn.v.md` *states*. Weak or
  omitted postconditions (or exports explicitly marked `- Unchecked:`) are not checked beyond
  memory/effect/type safety and VerifiedMark `0.5` vacuity gates.
- **Capability-Gated C FFI (`## Permissions: ffi`):** Modules in `plates/ffi/` (or user Plates
  explicitly granted `ffi`) cross into native OS/C shared libraries. Memory safety, thread safety,
  and ABI compliance inside external C libraries are outside Terrane's SMT proof boundary; FFI is
  quarantined under explicit `## Permissions: ffi` so reviewers see every FFI boundary in
  `.trn.v.md` diffs.
- **Timing & Microarchitectural Side Channels:** Terrane's native backends and Wasm emitter do not
  formally prove constant-time hardware execution against cache-timing or speculative-execution
  side channels.
- **Host OS Kernel, Hardware & External Process Bugs:** Syscall semantics, container isolation,
  and OS permissions are enforced by the host operating system.

---

## Trusted Computing Base (TCB) & Continuous Hardening

The following components are inside Terrane's **Trusted Computing Base** (bugs here could bypass
a verification check or miscompile a verified program):

1. **Compiler & Verifier Passes (`plates/compiler/`):** `sexpr_lexer`, `sexpr_parser`,
   `ir_checker`, `smt_vcgen`, `ir_opt`, `wasm_emit`, `spec_parser`, `plate_linker`,
   `spec_verify`, `orchestrator`.
2. **Native AOT Backends (`plates/native/`):** `x86_64_elf`, `arm64_elf`, `arm64_macho`,
   `x86_64_pe`, shared ISA/runtime stubs, and the embedded AOT SQLite runtime when linked.
3. **CLI & Tooling Dispatch (`plates/tools/`):** capability-scoped binaries (`terrane`,
   `terrane-verify`, `terrane-build`, `terrane-net`, `terrane-mcp`), where `terrane-verify` has
   **no `net` capability** and `terrane-build` has **no `net` or `smt` capability**.
4. **External SMT Solver (`z3`):** Used to discharge emitted SMT-LIB2 verification conditions.

### Mechanical Defenses Validating the TCB

- **Bit-Exact Self-Hosted Bootstrap (`Stage 0 -> Stage 1 -> Stage 2 == Stage 3`):** Every PR and
  release verifies bit-exact fixed-point convergence across all 5 native tool binaries on all 4
  platforms (`scripts/bootstrap-stage0.sh` / `.ps1`), rooted in SHA-256-pinned Stage-0 archives
  (`scripts/stage0-toolchain.lock`) plus architecture-neutral `.wasm` compiler seeds.
- **Nightly Cross-Backend Differential & Parser Fuzzing (`.github/workflows/nightly-tcb-fuzz.yml`,
  `scripts/run-tcb-fuzz.py`):** Runs daily across Linux `x86_64`, Linux `arm64`, macOS `arm64`,
  and Windows `x86_64` covering:
  1. Seeded Wasm-vs-Native AOT differential execution (`i64`, shifts, `f64`, SIMD128, structs,
     enums/`match`, closures, `arena_scope`, `switch`/`br_table`) + 4-target bit-exact determinism.
  2. `ir_opt` Alive2-style `QF_BV` translation validation (`--validate-opt`) across curated
     production modules and randomized optimizer-stressing IR.
  3. Untrusted-input crash/hang/OOM/path-traversal fuzzing across 12 parser families (HTTP/1.1,
     HTTP/2 + HPACK, TLS/X.509, JSON, XML, TOML, Protobuf, Deflate/Zlib/Gzip/Zstd, OCI Tar &
     Manifest, ELF64/Mach-O/PE32+ symbolizers, SQLite corrupted DB files, and the S-expr/Spec
     compiler front-end).
- **Nightly VerifiedMark §12 Mutation Testing (`.github/workflows/nightly-mutation.yml`,
  `scripts/run-mutation-tests.py`):** Enforces zero surviving trivial stubs and >= 80% operator
  mutation kill rate on core and cryptographic/TLS specs.
- **1.0 Compatibility & Spec-Strength Ratchets (`scripts/check-api-compat.py`,
  `scripts/check-file-sizes.sh`):** Blocks accidental widening of `plates/std/` capability ceilings
  or weakening of spec-strength baselines on every PR.

---

## Cryptography & TLS Audit Status

Pure-Terrane cryptography (`plates/std/crypto/*`: SHA-256/384/512, BLAKE3, HMAC, HKDF, AES-GCM,
ChaCha20-Poly1305, X25519, P-256, P-384, Ed25519, RSA-PSS/PKCS#1v1.5, X.509) and pure-Terrane
TLS 1.3 (`plates/ext/tls/*`) are verified with Z3 proofs, pass Wycheproof test vectors, and pass
live OpenSSL/HTTPS interop suites, **but have not yet undergone an independent third-party
cryptographic security audit**. Additionally:

- `ext/tls` does not currently perform online OCSP or CRL certificate revocation checks.
- Custom native codegen is not formally verified constant-time against microarchitectural side
  channels.

**Production guidance:** For high-assurance or FIPS-regulated TLS termination and key custody,
terminate TLS at an audited reverse proxy (Envoy, Caddy, Nginx, Cloudflare, AWS ALB) or bind the
host OS TLS/Keychain/Keystore stack through an explicitly audited `plates/ffi/` Plate.

---

## Supply-Chain Security & Verifying Releases

Every tagged GitHub Release publishes:
- `SHA256SUMS.txt` and machine-readable `terrane-release-manifest-<tag>.json`
- **SLSA Build Provenance attestations** (`actions/attest-build-provenance`) for all release
  archives, `SHA256SUMS.txt`, the release manifest, the portable VerifiedMark linter `.wasm`, and
  the multi-arch GHCR toolchain container image (`ghcr.io/bradwestness/terrane`, built with
  `provenance: mode=max` and `sbom: true`)

### Verifying a Downloaded Release Archive

```bash
# 1. Verify SHA-256 checksums against SHA256SUMS.txt (also done automatically by install.sh / install.ps1)
sha256sum -c SHA256SUMS.txt --ignore-missing

# 2. Verify GitHub SLSA Build Provenance attestation
gh attestation verify terrane-native-x86_64-unknown-linux-gnu.tar.gz \
  --repo bradwestness/terrane

# 3. Verify the multi-arch GHCR toolchain container image attestation
gh attestation verify oci://ghcr.io/bradwestness/terrane:v0.16.0 \
  --repo bradwestness/terrane
```

For third-party Plate dependencies fetched from OCI registries, `terrane fetch` pins immutable
BLAKE3 content digests in `terrane.lock` and enforces transitive capability attenuation via
`## Dependencies` `(allow: ...)`.

For the full docs-portal version of this threat model, see [docs/Security-and-Threat-Model.md](docs/Security-and-Threat-Model.md).
