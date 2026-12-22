# cli/verify/imports

Self-hosted VerifiedMark Core 0.4 `## Imports` (Section 10.4) workspace federation verifier:
enforces workspace-confined relative path resolution, cycle detection, capability attenuation,
and fail-closed `verifiedmark-report/0.5` / `0.4` / `0.3` `evidence[]` attestation receipt validation
(`<spec>.verified.json` sidecars and `--attestations` bundles) across foreign and Wasm profiles.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core`
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `verify_spec_imports(req_tlv: bytes) -> bytes`

Verifies all `## Imports` entries declared by a specification against mounted read-only workspace
files, sibling `<spec>.verified.json` sidecars, and an optional `--attestations` JSON bundle.
Returns `[0x00]` on success, or `[0x01][u32 fail_cnt]([u32 stage][u32 msg][u32 0])*` with
`stage = "dependencies"` on missing, stale, failing, mismatched-digest, capability-widening,
or cyclic imports.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `verify_sequence_participants(req_tlv: bytes) -> bytes`

Resolves explicit Mermaid `sequenceDiagram` participant bindings (`participant <Alias> as <workspace/module>` /
`actor <Alias> as <workspace/module>`) against mounted workspace module roots before export lookup,
failing closed at stage `dependencies` on missing, ambiguous, or unbound multi-receiver targets.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`
