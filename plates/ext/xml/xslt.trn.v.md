# ext/xml/xslt

Pure-Terrane, Z3-verified XSLT 1.0/2.0 stylesheet transformer built over `std/xml/doc` and
`std/xml/xpath` (`MAX_XSLT_DEPTH = 32`, `MAX_XSLT_STEPS = 50000`, `MAX_TEMPLATES = 128`).
Supports `<xsl:stylesheet>`/`<xsl:transform>`, `<xsl:output method="xml|html|text"/>`,
`<xsl:template match [mode] [priority]>`, `<xsl:apply-templates [select] [mode]>` + `<xsl:sort>`,
`<xsl:for-each>` + `<xsl:sort>`, `<xsl:value-of>`, `<xsl:copy-of>`, `<xsl:if>`,
`<xsl:choose>`/`<xsl:when>`/`<xsl:otherwise>`, `<xsl:variable>`, `<xsl:text>`, `<xsl:element>`,
`<xsl:attribute>`, literal result elements with Attribute Value Templates (`{...}`), and XSLT
built-in default rules.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/xml/doc` (allow: `alloc`)
- `std/xml/xpath` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Guidance
- Pure `Only: alloc` XSLT 1.0 stylesheet processor over `std/xml`; validate stylesheets via `xslt_validate` before `xslt_transform`.

## Behavior

### `xslt_validate(xslt_doc: bytes) -> bool`
Returns `true` iff `xslt_doc` parses as a well-formed, XXE-safe XML document whose root element
is `stylesheet` or `transform` in the `http://www.w3.org/1999/XSL/Transform` namespace.

| xslt_doc | returns |
| --- | --- |
| "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"/>" | true |
| "<t:transform version=\"1.0\" xmlns:t=\"http://www.w3.org/1999/XSL/Transform\"/>" | true |
| "<notxsl/>" | false |
| "<!DOCTYPE x><xsl:stylesheet xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"/>" | false |

### `xslt_transform(xml_doc: bytes, xslt_doc: bytes) -> bytes`
Transforms `xml_doc` using `xslt_doc`, returning `"\x00" + output` on success or `"\x01<reason>"`
on invalid XML/XSLT, XXE/DOCTYPE input, or budget error.
- Returns `len(result) >= 1`

| xml_doc | xslt_doc | returns |
| --- | --- | --- |
| "" | "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"/>" | "\x01invalid source XML" |
| "<a/>" | "<bad/>" | "\x01invalid XSLT stylesheet" |
| "<!DOCTYPE x><x/>" | "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"/>" | "\x01invalid source XML" |

### `xslt_transform_or_empty(xml_doc: bytes, xslt_doc: bytes) -> bytes`
Transforms `xml_doc` using `xslt_doc`, returning the rendered XML/HTML/text output or `""` on
error.

| xml_doc | xslt_doc | returns |
| --- | --- | --- |
| "<lib><book id=\"1\">Rust</book><book id=\"2\">Terrane</book></lib>" | "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"><xsl:template match=\"/\"><ul class=\"books\"><xsl:apply-templates select=\"/lib/book\"/></ul></xsl:template><xsl:template match=\"book\"><li data-id=\"{@id}\"><xsl:value-of select=\".\"/></li></xsl:template></xsl:stylesheet>" | "<ul class=\"books\"><li data-id=\"1\">Rust</li><li data-id=\"2\">Terrane</li></ul>" |
| "<nums><n>30</n><n>5</n><n>12</n></nums>" | "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"><xsl:output method=\"text\"/><xsl:template match=\"/\"><xsl:for-each select=\"//n\"><xsl:sort select=\".\" data-type=\"number\" order=\"ascending\"/><xsl:if test=\"position() > 1\">,</xsl:if><xsl:value-of select=\".\"/></xsl:for-each></xsl:template></xsl:stylesheet>" | "5,12,30" |
| "<r><v>10</v></r>" | "<xsl:stylesheet version=\"1.0\" xmlns:xsl=\"http://www.w3.org/1999/XSL/Transform\"><xsl:output method=\"text\"/><xsl:template match=\"/\"><xsl:variable name=\"x\" select=\"/r/v\"/><xsl:choose><xsl:when test=\"$x > 5\">big</xsl:when><xsl:otherwise>small</xsl:otherwise></xsl:choose></xsl:template></xsl:stylesheet>" | "big" |
| "<r/>" | "<bad/>" | "" |
