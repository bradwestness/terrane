# cli/gen

Pure-Terrane, Z3-verified hub-and-spoke **Verified Boundary Codegen** (`terrane gen`) substrate.
Defines the canonical `BDY1` Boundary IR (`cli/gen/ir`), deterministic VerifiedMark-ready Plate,
codec, guard, mock, and BLAKE3 drift-lock emitters (`cli/gen/emit`), and pluggable external-schema
spokes (`cli/gen/sql`, `cli/gen/openapi`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked
