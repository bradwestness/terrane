# ext/pave/testing

Zero-socket, pure-memory in-process HTTP controller test harness for `ext/http/app::AppHandler`
(`Only: alloc, async, clock, fs, io, net, rng`). Invokes handlers directly against synthetic HTTP/1.1
request buffers and parses response status, headers, and body without binding TCP ports or spawning
subprocesses.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Exercise `ext/http/app::AppHandler` closures directly in memory with zero TCP sockets (`test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`, `test_resp_header`, `test_resp_contains`, `test_assert_status`, `test_select_count`, `test_select_text`, `test_select_attr`) inside `tests/*_suite.trn.v.md`.

## Behavior

### `test_request(handler: ext/http/app::AppHandler, method: bytes, target: bytes, headers: bytes, body: bytes) -> TestResponse`

Constructs an HTTP/1.1 request in memory, invokes `handler(req, res)` directly in-process over a
256 KiB scratch response buffer, and parses the emitted HTTP/1.1 response into `TestResponse
{ status, headers, body, raw }`.

- Unchecked: `invokes AppHandler closure in-process over synthetic HTTP/1.1 buffers`

### `test_get(handler: ext/http/app::AppHandler, target: bytes) -> TestResponse`

Convenience wrapper issuing an in-process `GET <target>` request to `handler`.

- Unchecked: `delegates GET request to test_request`

### `test_post_form(handler: ext/http/app::AppHandler, target: bytes, form_body: bytes) -> TestResponse`

Convenience wrapper issuing an in-process `POST <target>` with `Content-Type:
application/x-www-form-urlencoded` to `handler`.

- Unchecked: `delegates form POST request to test_request`

### `test_pave_get(handler: ext/http/app::AppHandler, target: bytes) -> TestResponse`

Convenience wrapper issuing an in-process Pave HATEOAS `GET <target>` carrying `Pave-Request: true`.

- Unchecked: `delegates Pave GET request to test_request`

### `test_pave_post(handler: ext/http/app::AppHandler, target: bytes, form_body: bytes) -> TestResponse`

Convenience wrapper issuing an in-process Pave HATEOAS `POST <target>` carrying `Pave-Request: true`
and `Content-Type: application/x-www-form-urlencoded`.

- Unchecked: `delegates Pave POST request to test_request`

### `test_resp_header(r: TestResponse, name: bytes) -> bytes`

Performs a case-insensitive header lookup on `r.headers`, returning the trimmed value or empty
bytes if absent.

- Unchecked: `searches normalized TestResponse headers case-insensitively`

### `test_resp_contains(r: TestResponse, needle: bytes) -> bool`

Returns `true` iff `needle` occurs as a byte substring in `r.body`.

- Returns `len(needle) > 0 or result == true`
- Returns `len(needle) <= len(r.body) or result == false`

### `html_select_count(html: bytes, selector: bytes) -> int`

Pure-Terrane HTML/CSS selector matcher counting all elements in `html` matching `selector`
(supports tag, `#id`, `.class`, `[attr]`, `[attr="val"]`, compound selectors like
`input.err[name="title"]`, and descendant combinators like `section.card ul li`).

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

### `test_select_count(r: TestResponse, selector: bytes) -> int`

Counts elements in `r.body` matching CSS `selector`.

- Returns `result >= 0`
- Unchecked: `delegates CSS selector count on TestResponse.body to html_select_count`

### `test_select_text(r: TestResponse, selector: bytes) -> bytes`

Returns the inner plain text of the first element in `r.body` matching CSS `selector`.

- Unchecked: `delegates CSS selector text extraction on TestResponse.body to html_select_text`

### `test_select_attr(r: TestResponse, selector: bytes, attr: bytes) -> bytes`

Returns attribute `attr` of the first element in `r.body` matching CSS `selector`.

- Unchecked: `delegates CSS selector attribute extraction on TestResponse.body to html_select_attr`

### `test_assert_status(r: TestResponse, expected_status: int) -> bool`

Returns `true` iff `r.status == expected_status`.

- Returns `result == (r.status == expected_status)`
