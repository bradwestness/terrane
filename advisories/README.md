# Terrane Security Advisory Database (`advisories/`)

This directory holds Terrane's first-party, **BLAKE3-indexed OSV-compatible security advisory
database** for `std/*`, `ext/*`, and `ffi/*` Plates—maintained directly in the `bradwestness/terrane`
monorepo alongside the Plates themselves.

## How It Works

1. Each published advisory lives in a standalone JSON file named `TRN-YYYY-NNNN.json` (e.g.
   `advisories/TRN-2027-0001.json`).
2. `scripts/build-plate-indexes.py` (invoked automatically by `scripts/build-site.sh` on every
   merge to `main`) validates every `TRN-*.json` file and compiles them into the static index at
   `https://terrane.westness.cc/advisories/index.json`.
3. `terrane audit` (and `terrane outdated`) computes the canonical `terrane-plate-v1` **BLAKE3
   Merkle root** of every Plate resolved by your project—whether vendored in `.terrane/vendor/`,
   copied locally, or bundled inside your installed `terrane` toolchain—and matches it against
   `advisories/index.json` (or `--db <path>` for offline/air-gapped CI).

## Advisory Entry Schema (`TRN-YYYY-NNNN.json`)

```json
{
  "id": "TRN-2027-0001",
  "plate": "ext/tls",
  "severity": "high",
  "published": "2027-01-14T18:00:00Z",
  "aliases": ["CVE-2027-XXXXX", "GHSA-xxxx-xxxx-xxxx"],
  "summary": "Short description of the vulnerability and impact.",
  "affected_blake3": [
    "91de4401..."
  ],
  "fixed_blake3": "44fa09c2...",
  "fixed_source": "oci://ghcr.io/bradwestness/terrane/ext-tls:v1",
  "references": [
    "https://github.com/bradwestness/terrane/security/advisories/GHSA-xxxx-xxxx-xxxx"
  ]
}
```

### Field Notes
- **`affected_blake3`**: One or more canonical 64-hex `terrane-plate-v1` BLAKE3 Merkle roots (or
  prefixes) of vulnerable Plate snapshots. Because matching is content-addressed by BLAKE3, even
  vendored or renamed copies of vulnerable Plates are caught reliably.
- **`fixed_blake3`** / **`fixed_source`**: The patched BLAKE3 Merkle root and OCI track reference
  so `terrane audit` can recommend an exact remediation (`terrane update <plate>` for `ext/*` and
  `ffi/*`, or `terrane upgrade` for `std/*`).
- **`severity`**: One of `"low"`, `"medium"`, `"high"`, or `"critical"`.

See [SECURITY.md](../SECURITY.md) for how to report a vulnerability privately.
