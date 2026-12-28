# Security & 1.0 TCB Threat Model

This guide documents Terrane's **1.0 security boundary**, what `terrane verify` mechanically proves
(and what it intentionally does not), the **Trusted Computing Base (TCB)** and its continuous
fuzzing/mutation defenses, the **cryptography audit status**, and how to cryptographically verify
Terrane releases using **SHA-256 manifests and SLSA build provenance attestations**.

> To report a vulnerability privately, see [`SECURITY.md`](https://github.com/bradwestness/terrane/blob/main/SECURITY.md)
> and use [GitHub Security Advisories](https://github.com/bradwestness/terrane/security/advisories/new).

---

## 1. Security Boundary: What `terrane verify` Proves vs. Does Not

By default, `terrane verify`, `terrane build`, and `terrane run` fail closed until a Plate passes
all static, SMT, and executable verification stages.

| Property | Mechanically Checked? | Notes / Escape Hatches |
| :--- | :---: | :--- |
| Capability & effect confinement (`## Permissions`, `## Dependencies` `allow:`) | **Yes** | Checked transitively across all calls, closures, and ancestor `_plate.trn.v.md` ceilings |
| Memory safety (bounds, aliasing, UAF across `arena_scope`, OOM abort) | **Yes** (Safe IR) | Guaranteed for all non-`ffi` Terrane code; `ffi` crosses into C shared libraries |
| Arithmetic safety (`div`/`rem` non-zero, `Overflow: checked`/`bv`) | **Yes** | Proven by Z3 per module overflow mode (`unbounded`, `checked`, or `bv`) |
| Loop & recursion termination | **Yes** | Proven via `(decreases ...)` measures and structured `for` loops |
| Functional contracts (`Given`, `Returns`, `## Invariants`, quantifiers) | **Yes** | Checked only as strongly as authored in `.trn.v.md` (guarded by Stage 10 vacuity checks) |
| Executable examples, seeded fuzz properties & Mermaid FSMs | **Yes** | Run inside the sandboxed Wasm/native oracle; `- Unchecked:` exports are surfaced explicitly |
| `ir_opt` optimizer soundness | **Opt-in (`--validate-opt`)** | Alive2-style `QF_BV` translation validation + nightly differential fuzzing |
| Independent proof certificates | **Opt-in (`--emit-proof` / `--check-proof`)** | Emits/re-verifies standalone SMT-LIB2 proof bundles |
| External C shared libraries (`## Permissions: ffi`) | **No** | Quarantined under `plates/ffi/` and explicit `ffi` permission ceilings |
| Timing / cache side-channel freedom | **No** | Not formally proved constant-time across native AOT codegen |
| OS kernel, container runtime & hardware bugs | **No** | Enforced by host OS and deployment environment |

---

## 2. Trusted Computing Base (TCB) & Continuous Hardening

Terrane minimizes its TCB and splits the toolchain into **five least-privilege native binaries**:

| Binary | Role | Notable Capability Restrictions |
| :--- | :--- | :--- |
| `terrane` | Thin dispatcher shim | Routes argv to sibling tool binaries |
| `terrane-verify` | Lexer, parser, checker, Z3 verifier, test runner, coverage | **No `net` capability** |
| `terrane-build` | Native AOT emitter (ELF64/Mach-O/PE32+/JNI/iOS), OCI/app bundler, symbolizer | **No `net` or `smt` capability** |
| `terrane-net` | OCI registry push/fetch, `terrane dev`, `terrane upgrade` | Network-scoped operations only |
| `terrane-mcp` | JSON-RPC 2.0 MCP Oracle, LSP, `init`, `doc`, `gen` | Delegates verification to `terrane-verify` |

### Continuous TCB Validation

1. **Bit-Exact Self-Hosting Fixed Point (`Stage 0 -> Stage 1 -> Stage 2 == Stage 3`):**
   Every PR and release runs `./scripts/bootstrap-stage0.sh` (and `.ps1` on Windows), verifying
   bit-for-bit identical native tool binaries across all 4 release platforms from SHA-256-pinned
   Stage-0 archives (`scripts/stage0-toolchain.lock`) plus bit-exact `.wasm` fallback seeds.
2. **Nightly Cross-Backend Differential & Parser Fuzzing (`.github/workflows/nightly-tcb-fuzz.yml`):**
   Runs `scripts/run-tcb-fuzz.py` daily across Linux `x86_64`, Linux `arm64`, macOS `arm64`, and
   Windows `x86_64` with a rotating UTC date seed (and a fast `--quick` smoke run on every PR):
   - **`diff` track:** Compares Terrane's Wasm interpreter bit-for-bit against native AOT execution
     across randomized `i64` arithmetic, shifts, `f64`, 128-bit SIMD (`v128` vs. SSE2/NEON),
     `struct`/`enum`/`match`, first-class closures, `arena_scope`, and `switch`/`br_table`, plus
     bit-exact determinism checks across all 4 native AOT targets.
   - **`opt_tv` track:** Runs `terrane verify --validate-opt` (Alive2-style `QF_BV` translation
     validation) across curated `std/`/`ext/` modules and randomized optimizer-stressing IR.
   - **`parsers` track:** Feeds thousands of seeded, truncated, bit-flipped, and deeply-nested
     untrusted inputs inside `(arena_scope ...)` into **12 parser families** (HTTP/1.1, HTTP/2 +
     HPACK, TLS/X.509, JSON, XML, TOML, Protobuf, Deflate/Zlib/Gzip/Zstd, OCI Tar/Manifest/Ref
     with sandbox path-traversal confinement verification, ELF64/Mach-O/PE32+ symbolizers,
     corrupted SQLite `.db` files, and the S-expr/VerifiedMark compiler front-end).
3. **Nightly VerifiedMark §12 Mutation Testing (`.github/workflows/nightly-mutation.yml`):**
   Runs `scripts/run-mutation-tests.py` against core and crypto/TLS specs (`std/core/sort`,
   `std/crypto/ed25519`, `std/crypto/rsa`, `ext/tls/verify`), enforcing **0 surviving trivial
   stubs** and a `>= 80%` operator mutation kill rate.

Run the local TCB fuzz harness anytime:

```bash
# Fast smoke check (~3 seconds)
python3 scripts/run-tcb-fuzz.py --quick

# Deep seeded sweep (~24,576 parser inputs + 24 diff programs + 12 opt_tv cases)
python3 scripts/run-tcb-fuzz.py --seed 20261227 --diff-cases 24 --opt-tv-cases 12 --parser-iters 2048
```

---

## 3. Cryptography & TLS Audit Status

Pure-Terrane cryptography (`plates/std/crypto/*`) and TLS 1.3 (`plates/ext/tls/*`) are verified
with Z3 proofs, pass Wycheproof cryptographic test vectors, and pass live OpenSSL/HTTPS interop
suites, **but have not undergone an independent third-party security audit**.

- `ext/tls` does not currently perform CRL or OCSP certificate revocation checks.
- Native codegen is not formally verified constant-time against hardware timing/cache side channels.
- **Recommended production patterns when audited or FIPS-validated cryptography is required:**
  - Terminate external TLS at an audited reverse proxy (Envoy, Caddy, Nginx, Cloudflare, AWS ALB)
    and run verified Terrane services behind it.
  - Or delegate TLS/Keychain/Keystore operations to the host OS through an explicitly capability-gated
    `plates/ffi/` Plate (such as `ffi/keychain` on desktop or Android Keystore / iOS Keychain on
    Pave Mobile).

---

## 4. Supply-Chain Attestations & Verifying Releases

Every GitHub Release built by `.github/workflows/release.yml` publishes:
1. **`SHA256SUMS.txt`** — canonical SHA-256 digests of all 4 native toolchain archives and the
   portable VerifiedMark linter `.wasm` (verified automatically by `install.sh` and `install.ps1`).
2. **`terrane-release-manifest-<tag>.json`** — structured JSON manifest recording tag, commit SHA,
   Stage-0 bootstrap version, asset sizes, SHA-256 digests, and verification commands.
3. **GitHub SLSA Build Provenance Attestations** (`actions/attest-build-provenance@v2`) cryptographically
   signing every release archive, `SHA256SUMS.txt`, the release manifest, the linter `.wasm`, and
   the multi-arch GHCR container image (`ghcr.io/bradwestness/terrane`, published with Docker
   `provenance: mode=max` and `sbom: true`).

```bash
# Verify a downloaded release archive via SHA-256
sha256sum -c SHA256SUMS.txt --ignore-missing

# Verify SLSA Build Provenance via GitHub CLI
gh attestation verify terrane-native-x86_64-unknown-linux-gnu.tar.gz \
  --repo bradwestness/terrane

# Verify the multi-arch GHCR toolchain container image
gh attestation verify oci://ghcr.io/bradwestness/terrane:v0.16.0 \
  --repo bradwestness/terrane
```

### Third-Party & Out-of-Band Plate Dependencies

Plates fetched from OCI v1.1 registries via `terrane fetch` or patched out-of-band via `terrane update`
are pinned by immutable **BLAKE3 content digests** in `terrane.lock`, installed into
`.terrane/vendor/plates/` (overriding bundled toolchain copies), and bounded by explicit transitive
capability attenuation in `## Dependencies` (`- \`dep\` (allow: \`alloc\`)`).

- **Capability-Widening Protection:** `terrane update` verifies the downloaded Plate's actual
  `_plate.trn.v.md` `## Permissions` ceiling before installing and refuses any update that silently
  adds new capabilities unless `--allow-cap-change` is explicitly passed.
- **BLAKE3-Indexed Security Advisories (`terrane audit`):** First-party advisories live in
  `advisories/` (compiled into `https://terrane.westness.cc/advisories/index.json`). Run
  `terrane audit` (or `terrane audit --offline --db <file> --json` in air-gapped CI) to verify every
  resolved vendored and bundled Plate Merkle root against known advisories.

See [[Terranes & Plates|Modules-and-Packages]] and [[Compatibility & Support Policy|Compatibility-Policy]].
