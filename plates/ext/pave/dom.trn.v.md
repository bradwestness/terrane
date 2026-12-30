# ext/pave/dom

Pure-Terrane `Only: alloc` HTML/CSS selector engine (`html_select_count`, `html_select_text`,
`html_select_attr`) for deterministic view & template assertions inside `terrane test` suites.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Use `ext/pave/dom` directly in `Only: alloc` view test suites (`terrane test`), or via `ext/pave/testing` (`test_select_count`, `test_select_text`, `test_select_attr`) in full `AppHandler` controller tests.

## Behavior

### `html_select_count(html: bytes, selector: bytes) -> int`

Counts all elements in `html` matching CSS `selector` (supports tag, `#id`, `.class`, `[attr]`,
`[attr="val"]`, compound selectors like `input.err[name="title"]`, and descendant combinators like
`section.card ul li`).

- Returns `result >= 0`

| html | selector | returns |
| --- | --- | --- |
| "<ul id=\"notes\"><li class=\"item\">A</li><li class=\"item pinned\">B</li></ul>" | "#notes li.item" | 2 |
| "<ul id=\"notes\"><li class=\"item\">A</li><li class=\"item pinned\">B</li></ul>" | "li.pinned" | 1 |
| "<form><input name=\"title\" aria-invalid=\"true\"><small role=\"alert\">Err</small></form>" | "input[name=\"title\"][aria-invalid=\"true\"]" | 1 |
| "<div><span>ok</span></div>" | "section span" | 0 |

### `html_select_text(html: bytes, selector: bytes) -> bytes`

Returns the inner plain text (nested HTML tags stripped, common HTML entities decoded) of the first
element in `html` matching `selector`, or empty bytes if unmatched.

| html | selector | returns |
| --- | --- | --- |
| "<section class=\"card\"><h2>Hello &amp; <em>World</em></h2></section>" | "section.card h2" | "Hello & World" |
| "<small role=\"alert\">Title &lt;required&gt;</small>" | "[role=\"alert\"]" | "Title <required>" |
| "<p>Hi</p>" | "h1" | "" |

### `html_select_attr(html: bytes, selector: bytes, attr: bytes) -> bytes`

Returns the HTML-entity-decoded value of attribute `attr` on the first element in `html` matching
`selector` (or `""` if unmatched or absent).

| html | selector | attr | returns |
| --- | --- | --- | --- |
| "<a class=\"cta\" href=\"/notes?a=1&amp;b=2\">Go</a>" | "a.cta" | "href" | "/notes?a=1&b=2" |
| "<input name=\"title\" aria-describedby=\"err-title\">" | "input[name=\"title\"]" | "aria-describedby" | "err-title" |
| "<p>No attr</p>" | "p" | "id" | "" |
