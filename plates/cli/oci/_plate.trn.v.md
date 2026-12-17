# cli/oci

Self-hosted OCI Distribution Spec v1.1 codecs (`tar` deterministic POSIX USTAR bundler & hardened
extractor over confined `fs`, plus `ref_codec` OCI reference parser & URL builder).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
