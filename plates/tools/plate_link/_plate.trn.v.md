# tools/plate_link

Reusable multi-module Plate resolution and cross-plate dependency linking library shared across
`terrane-build`, `terrane-verify`, and `terrane-net`.

## Permissions
- Only: `alloc, io, fs`

## Limits
- Wasm size: <= 640 KB
- Memory: <= 32 MB
- Fuel: <= 100,000,000
- Max fn params: <= 8
- Max fn branches: <= 60
- Max loop depth: <= 3
- Max fn lines: <= 140
- Max file lines: <= 400
