# compiler

Directory-wide capability and resource ceiling for all self-hosted compiler passes.
Every spec under `plates/compiler/` inherits these bounds and cannot widen them.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 56 KB
- Memory: <= 512 KB
- Fuel: <= 25,000
