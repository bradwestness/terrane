# std/xml/xpath

Pure-Terrane, Z3-verified XPath 1.0/2.0 expression parser and bounded evaluator over `std/xml/doc`
`XML1` binary DOMs (`MAX_XP_DEPTH = 24`, `MAX_STEPS = 50000`, `MAX_NS_ITEMS = 1024`). Supports
axes (`/`, `//`, `child::`, `descendant::`, `descendant-or-self::`, `parent::`, `self::`,
`attribute::`/`@`, `following-sibling::`, `preceding-sibling::`, `ancestor::`,
`ancestor-or-self::`), node tests (`*`, QName/local name, `text()`, `comment()`,
`processing-instruction()`, `node()`), union (`|`), predicates (`[1]`, `[last()]`,
`[position() <= N]`, comparisons, `and`/`or`/`not`), arithmetic (`+`, `-`, `*`, `div`, `mod`),
variable environments (`$var` for XSLT/XQuery), and core XPath functions.

## Constants
- `XP_NODESET = 0`
- `XP_STRING = 1`
- `XP_NUMBER = 2`
- `XP_BOOL = 3`
- `XP_ERR = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/xml/doc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `xpath_env_bind(env: bytes, name: bytes, val: bytes) -> bytes`
Returns a new variable environment with `$name` bound to tagged XPath value `val` (newest
binding shadows earlier bindings of the same name).
- Returns `len(result) >= len(env)`

| env | name | val | returns |
| --- | --- | --- | --- |
| "" | "x" | "\x01hi" | "\x01\x00\x00\x00x\x03\x00\x00\x00\x01hi" |

### `xpath_env_get(env: bytes, name: bytes) -> bytes`
Looks up the most recent binding for `name` in `env`, returning the tagged XPath value or `""`
if unbound.

| env | name | returns |
| --- | --- | --- |
| "" | "x" | "" |
| "\x01\x00\x00\x00x\x03\x00\x00\x00\x01hi" | "x" | "\x01hi" |
| "\x01\x00\x00\x00x\x03\x00\x00\x00\x01hi" | "y" | "" |

### `xpath_val_nodeset_len(v: bytes) -> int`
Returns the number of items in a tagged `XP_NODESET` value `v`, or `0` if `v` is not a valid
node-set.
- Returns `0 <= result <= 1024`

| v | returns |
| --- | --- |
| "" | 0 |
| "\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 1 |
| "\x01abc" | 0 |

### `xpath_val_node_id(v: bytes, idx: int) -> int`
Returns the DOM node ID of item `idx` in node-set `v`, or `-1` if out of bounds.
- Returns `-1 <= result <= 2047`

| v | idx | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "\x00\x01\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00" | 0 | 2 |

### `xpath_val_attr_idx(v: bytes, idx: int) -> int`
Returns the attribute index (`>= 0`) of item `idx` in node-set `v`, or `-1` if the item is a
non-attribute DOM node or out of bounds.
- Returns `-1 <= result <= 4095`

| v | idx | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "\x00\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00" | 0 | 0 |
| "\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 0 | -1 |

### `xpath_val_to_string(dom: bytes, v: bytes) -> bytes`
Converts a tagged XPath value `v` to its XPath 1.0 string representation against `dom`.

| dom | v | returns |
| --- | --- | --- |
| "" | "\x01hello" | "hello" |
| "" | "\x03\x01" | "true" |
| "" | "\x03\x00" | "false" |
| "" | "\x02\x2a\x00\x00\x00\x00\x00\x00\x00" | "42" |

### `xpath_val_to_bool(dom: bytes, v: bytes) -> bool`
Converts a tagged XPath value `v` to its XPath 1.0 boolean value.

| dom | v | returns |
| --- | --- | --- |
| "" | "\x01hello" | true |
| "" | "\x01" | false |
| "" | "\x03\x01" | true |
| "" | "\x03\x00" | false |
| "" | "\x02\x00\x00\x00\x00\x00\x00\x00\x00" | false |
| "" | "\x02\x05\x00\x00\x00\x00\x00\x00\x00" | true |

### `xpath_val_to_i64(dom: bytes, v: bytes) -> int`
Converts a tagged XPath value `v` to a signed 64-bit integer (returning `0` on non-numeric
values).

| dom | v | returns |
| --- | --- | --- |
| "" | "\x02\x2a\x00\x00\x00\x00\x00\x00\x00" | 42 |
| "" | "\x01-17" | -17 |
| "" | "\x03\x01" | 1 |
| "" | "\x03\x00" | 0 |

### `xpath_eval_env(dom: bytes, ctx_node: int, pos: int, size: int, expr: bytes, env: bytes) -> bytes`
Evaluates XPath expression `expr` against valid `XML1` DOM `dom` with context node `ctx_node`,
1-based context position `pos`, context size `size`, and variable environment `env`. Returns a
tagged `XP_*` value (`XP_ERR` on invalid DOM, syntax error, or budget exceeded).
- Returns `len(result) >= 1`

| dom | ctx_node | pos | size | expr | env | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "" | 0 | 1 | 1 | "1" | "" | "\x04invalid XML DOM" |
| "XML1\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x3c\x00\x00\x00\x01\x00\x00\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00a" | 0 | 2 | 5 | "concat(name(), ':', position(), '/', last())" | "" | "\x01a:2/5" |

### `xpath_eval(dom: bytes, ctx_node: int, expr: bytes) -> bytes`
Evaluates XPath expression `expr` against `dom` at `ctx_node` with position `1`, size `1`, and
an empty environment.
- Returns `len(result) >= 1`

| dom | ctx_node | expr | returns |
| --- | --- | --- | --- |
| "" | 0 | "1" | "\x04invalid XML DOM" |
| "XML1\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x3c\x00\x00\x00\x01\x00\x00\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00a" | 0 | "local-name()" | "\x01a" |

### `xpath_select_text(xml: bytes, expr: bytes) -> bytes`
Parses `xml` and evaluates `expr` from the document root, returning the XPath string value of
the result (or `""` on error or empty result).

| xml | expr | returns |
| --- | --- | --- |
| "<lib><book id=\"b1\"><title>Terrane</title></book><book id=\"b2\"><title>Wasm</title></book></lib>" | "//book[@id='b2']/title/text()" | "Wasm" |
| "<lib><book>A</book><book>B</book><book>C</book></lib>" | "/lib/book[last()]" | "C" |
| "<ns:root xmlns:ns=\"urn:x\"><ns:item>ok</ns:item></ns:root>" | "concat(namespace-uri(/root), ':', //item)" | "urn:x:ok" |
| "<r>  hello   world \n </r>" | "normalize-space(/r)" | "hello world" |
| "<!DOCTYPE x><x/>" | "/x" | "" |

### `xpath_select_texts_nl(xml: bytes, expr: bytes) -> bytes`
Parses `xml` and evaluates `expr`, joining the string-value of every node in a resulting
node-set with `'\n'` (or returning the scalar string value for non-node-sets, or `""` on error).

| xml | expr | returns |
| --- | --- | --- |
| "<r><a>1</a><a>2</a><b>3</b></r>" | "/r/a | /r/b" | "1\n2\n3" |
| "<r><x k=\"p\"/><x k=\"q\"/></r>" | "//x/@k" | "p\nq" |
| "" | "/r" | "" |

### `xpath_count(xml: bytes, expr: bytes) -> int`
Parses `xml` and evaluates `expr`, returning the number of matched nodes (or `0` on error or
non-node-set result).
- Returns `0 <= result <= 1024`

| xml | expr | returns |
| --- | --- | --- |
| "<r><a p=\"10\"/><a p=\"25\"/><a p=\"30\"/></r>" | "//a[@p >= 20]" | 2 |
| "<r><a/><b/></r>" | "/r/*" | 2 |
| "<!DOCTYPE x><x/>" | "/*" | 0 |

### `xpath_eval_bool(xml: bytes, expr: bytes) -> bool`
Parses `xml` and evaluates `expr` as an XPath boolean (returning `false` on error).

| xml | expr | returns |
| --- | --- | --- |
| "<r><a>hello world</a></r>" | "contains(/r/a, 'world') and starts-with(/r/a, 'hello')" | true |
| "<r><a>hello</a></r>" | "not(contains(/r/a, 'world'))" | true |
| "<r><a>hello</a></r>" | "string-length(/r/a) = 99" | false |

### `xpath_eval_i64(xml: bytes, expr: bytes, fallback: int) -> int`
Parses `xml` and evaluates `expr` as a signed 64-bit integer, returning `fallback` on parse or
evaluation error.

| xml | expr | fallback | returns |
| --- | --- | --- | --- |
| "<cart><p>10</p><p>25</p><p>7</p></cart>" | "sum(//p)" | -1 | 42 |
| "<r><a/><a/><a/></r>" | "count(//a) * 10 + 5" | -1 | 35 |
| "<r/>" | "10 div 3 + 10 mod 3" | -1 | 4 |
| "" | "1 + 2" | -99 | -99 |
