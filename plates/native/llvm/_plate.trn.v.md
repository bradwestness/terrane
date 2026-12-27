# native/llvm

Optional zero-dependency LLVM IR (`.ll`) backend emitting opaque-pointer LLVM 18+ textual IR
annotated with Z3-verified `nsw`, `inbounds`, `noalias`, `readonly`, `dereferenceable(16)`,
`!invariant.load`, and `@llvm.assume` metadata so CPU-bound Terrane kernels can opt into
LLVM `-O3` auto-vectorization and cross-target codegen (`clang -O3 out.ll -o out`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 250
- Max file lines: <= 500
