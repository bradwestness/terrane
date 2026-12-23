# ext/xml

Pure-Terrane, Z3-verified XSLT 1.0/2.0 stylesheet transformer (`ext/xml/xslt`) and XQuery 1.0/3.1
FLWOR query engine (`ext/xml/xquery`) built strictly over `std/xml/doc` and `std/xml/xpath`.
Inherits structural XXE and Billion Laughs immunity from `std/xml/doc` and enforces strict
recursion depth and execution step budgets.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/xml` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
