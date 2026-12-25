# tools/common

Shared pure utilities (`util`), content-addressed `.trno` cache helpers (`trno`), automatic
bounded `.terrane/cache` eviction & compact sharded proof index (`cache`), and thin native
OS sibling-dispatch helpers (`os`) for all five capability-scoped `terrane` tool binaries, with zero
compiler, SMT, network, or native-codegen dependencies.

## Permissions
- Only: `alloc, io, fs`

## Limits
- Wasm size: <= 128 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 8
- Max fn branches: <= 40
- Max loop depth: <= 3
- Max fn lines: <= 120
- Max file lines: <= 500
