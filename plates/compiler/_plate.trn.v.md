# compiler

Directory-wide capability and resource ceiling for all self-hosted compiler passes.
Every spec under `plates/compiler/` inherits these bounds and cannot widen them.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 72 KB
- Memory: <= 512 KB
- Fuel: <= 25,000
- Max fn params: <= 18
- Max fn branches: <= 150
- Max loop depth: <= 4
- Max fn lines: <= 850
- Max file lines: <= 4,800
