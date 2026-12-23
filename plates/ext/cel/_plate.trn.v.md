# ext/cel

Pure-Terrane, Z3-verified Google Common Expression Language (CEL) runtime evaluation, schema-checked
SQL `WHERE` compilation, and declarative HTTP ABAC/RBAC policy middleware built over `std/cel/ast`,
`std/json`, and `ext/sql`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
