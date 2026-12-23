# std/xml/tests/xml_suite

Unit tests for `std/xml/doc` and `std/xml/xpath` covering XML 1.0 + Namespaces 1.0 parsing,
canonical/compact/pretty serialization, XXE & Billion Laughs fail-closed rejection, XPath axes,
predicates, unions, variable environments, and core XPath functions.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/xml` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_xml_doc_and_security() -> bool`
Verifies XML 1.0 + Namespaces 1.0 parsing, DOM inspection, entity/CDATA/PI/comment handling,
compact/canonical/pretty serialization, and XXE/Billion-Laughs/malformed rejection.

### `test_xpath_axes_predicates_and_funcs() -> bool`
Verifies XPath 1.0/2.0 axes (`child`, `descendant`, `parent`, `attribute`, `following-sibling`,
`preceding-sibling`, `ancestor`), predicates, unions, `$var` bindings, and core functions.
