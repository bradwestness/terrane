# ext/xml/tests/ext_xml_suite

Unit tests for `ext/xml/xslt` and `ext/xml/xquery` covering XSLT 1.0/2.0 templates, modes,
priorities, `<xsl:sort>`, `<xsl:choose>`, `<xsl:variable>`, `<xsl:copy-of>`, `<xsl:element>`,
`<xsl:attribute>`, HTML/text output, AVTs, XQuery FLWOR (`for`/`let`/`where`/`order by`/`return`),
joins, integer ranges, user-defined functions, nested constructors, and XXE blocking.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/xml` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked

## Tests

### `test_xslt_modes_sort_vars_and_html() -> bool`
Verifies XSLT 1.0/2.0 template dispatch, modes, `<xsl:sort>`, `<xsl:variable>`, `<xsl:copy-of>`,
`<xsl:element>`/`<xsl:attribute>`, HTML void elements, AVTs, and XXE rejection.

### `test_xquery_flwor_funcs_and_constructors() -> bool`
Verifies XQuery 1.0/3.1 FLWOR, multi-`for` joins, `order by descending`, `declare function`,
`if/then/else`, nested element constructors, comments, and XXE rejection.
