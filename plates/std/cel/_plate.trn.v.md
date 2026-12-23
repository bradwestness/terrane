# std/cel

Pure-Terrane, Z3-verified Google Common Expression Language (CEL) lexer, Pratt parser, and
compact `CEL1` binary AST validator/inspector (`std/cel/ast`). Shared by both `cli/gen`
(boundary schema validation lowering) and `ext/cel` (runtime JSON evaluation, SQL `WHERE`
compilation, and HTTP ABAC policy middleware).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked
- Max file lines: <= 500
