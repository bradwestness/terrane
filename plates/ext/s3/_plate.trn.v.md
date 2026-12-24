# ext/s3

Pure-Terrane, Z3-verified S3-compatible object storage client (`ext/s3/xml`, `ext/s3/client`)
supporting AWS S3, Cloudflare R2, MinIO, and RustFS via AWS Signature Version 4 (`std/crypto/sigv4`),
XXE-immune XML parsing (`std/xml/doc`), TLS 1.3 (`ext/http/client`), and presigned GET URLs.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/xml` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
