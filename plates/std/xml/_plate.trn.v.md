# std/xml

Pure-Terrane, Z3-verified XML 1.0 + Namespaces 1.0 parser, flat `XML1` binary DOM inspector,
canonical/pretty serializer (`std/xml/doc`), and bounded XPath 1.0/2.0 selector engine
(`std/xml/xpath`). Structurally immune to XXE and Billion Laughs entity-expansion attacks:
`<!DOCTYPE` and `<!ENTITY` declarations are rejected fail-closed with zero external resolution,
and recursion depth, node counts, attribute counts, and XPath evaluation steps are strictly
bounded.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
