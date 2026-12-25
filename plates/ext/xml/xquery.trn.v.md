# ext/xml/xquery

Pure-Terrane, Z3-verified XQuery 1.0/3.1 FLWOR query engine built over `std/xml/doc` and
`std/xml/xpath` (`MAX_XQ_DEPTH = 24`, `MAX_XQ_STEPS = 50000`, `MAX_XQ_FUNCS = 32`,
`MAX_FLWOR_TUPLES = 256`). Supports `(: ... :)` comments, `declare function local:fn($a, ...) { ... };`
user-defined functions, FLWOR expressions (`for`, `let`, `where`, `order by ... ascending|descending`,
`return`), integer ranges (`a to b`), `if (...) then ... else ...`, direct XML element constructors
with `{...}` enclosed expression interpolation, and inherits structural XXE/Billion-Laughs
immunity from `std/xml/doc`.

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
- Pure `Only: alloc` XPath/XQuery evaluator over `std/xml`; call `xquery_validate` on untrusted queries before `xquery_eval`.

## Behavior

### `xquery_validate(query: bytes) -> bool`
Returns `true` iff `query` has valid `declare function` prolog syntax and balanced delimiters
(parentheses, braces, brackets, strings, and `(: ... :)` comments) with a non-empty body.

| query | returns |
| --- | --- |
| "for $x in //item return <p>{$x/text()}</p>" | true |
| "declare function local:wrap($t) { <b>{$t}</b> }; local:wrap('hi')" | true |
| "" | false |
| "for $x in //item return <p>{$x" | false |

### `xquery_eval(xml_doc: bytes, query: bytes) -> bytes`
Evaluates XQuery `query` against `xml_doc`, returning `"\x00" + output` on success or
`"\x01<reason>"` on invalid XML, XXE/DOCTYPE input, syntax error, or budget exceeded.
- Returns `len(result) >= 1`

| xml_doc | query | returns |
| --- | --- | --- |
| "" | "//a" | "\x01invalid source XML" |
| "<!DOCTYPE x><x/>" | "//x" | "\x01invalid source XML" |
| "<r/>" | "" | "\x01empty XQuery" |

### `xquery_eval_or_empty(xml_doc: bytes, query: bytes) -> bytes`
Evaluates XQuery `query` against `xml_doc`, returning the serialized result bytes or `""` on
error.

| xml_doc | query | returns |
| --- | --- | --- |
| "<lib><book id=\"1\"><title>Zebra</title><price>30</price></book><book id=\"2\"><title>Alpha</title><price>15</price></book><book id=\"3\"><title>Beta</title><price>25</price></book></lib>" | "<list>{for $b in //book let $p := $b/price where $p >= 20 order by $b/title ascending return <item id=\"{$b/@id}\">{$b/title/text()}</item>}</list>" | "<list><item id=\"3\">Beta</item><item id=\"1\">Zebra</item></list>" |
| "<lib><book><title>Terrane</title></book></lib>" | "declare function local:tag($k, $v) { <meta key=\"{$k}\">{$v}</meta> }; local:tag('book', //book/title/text())" | "<meta key=\"book\">Terrane</meta>" |
| "<nums><v>10</v></nums>" | "if (//v > 5) then <ok>high</ok> else <ok>low</ok>" | "<ok>high</ok>" |
| "<r/>" | "<seq>{for $i in 1 to 3 return <n>{$i}</n>}</seq>" | "<seq><n>1</n><n>2</n><n>3</n></seq>" |
| "<!DOCTYPE x><x/>" | "//x" | "" |
