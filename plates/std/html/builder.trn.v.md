# std/html/builder

Pure HTML5 auto-escaping structured HTML builder (`HtmlBuilder`) with Z3-verified balanced tag
nesting (`depth`), open-tag attribute framing (`in_open_tag`), HTML entity escaping (`&`, `<`,
`>`, `"`, `'`), and strict allowlist URL scheme validation (`html_safe_href`).

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 12 KB
- Fuel: <= 250,000
- Overflow: checked

## Invariants
- `HtmlBuilder`: `0 <= count <= len(data) and 0 <= in_open_tag <= 1 and 0 <= depth <= 64`

## Guidance
- Context-aware XSS-escaping HTML builder with Z3-proved `in_open_tag` state machine. For full pages and partials in web apps, prefer compile-time verified Pave `views/*.html` templates (`@extends`/`@slot`/`@include`/`@each`) over assembling pages manually.

## Behavior

### `html_new(cap: int) -> HtmlBuilder`

Allocates an empty `HtmlBuilder` with initial byte capacity `cap`.

- Given `0 <= cap <= 65536`
- Returns `result.count == 0 and result.in_open_tag == 0 and result.depth == 0`

### `html_doctype(h: HtmlBuilder) -> unit`

Emits the standard HTML5 document type declaration `<!DOCTYPE html>` at the document root.

- Given `h.depth == 0 and h.in_open_tag == 0`
- Returns `h.count >= old(h.count) and h.in_open_tag == 0 and h.depth == 0`

### `html_open(h: HtmlBuilder, tag: bytes) -> unit`

Opens a non-void HTML element (`<tag`), closing any pending parent start tag first and incrementing nesting `depth` by 1. Sanitizes `tag` to valid ASCII tag bytes (`A-Z`, `a-z`, `0-9`, `-`, `_`, `:`).

- Given `h.depth < 64`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth) + 1`

### `html_void(h: HtmlBuilder, tag: bytes) -> unit`

Opens an HTML5 void element (`<input`, `<meta`, `<link`, `<br`, `<hr`, `<img`), closing any pending parent start tag first while keeping `depth` unchanged. Subsequent `html_attr*` calls attach attributes to the void element until the next element, text, close, or finish closes `>`.

- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `html_attr(h: HtmlBuilder, name: bytes, value: bytes) -> unit`

Appends an auto-escaped attribute (` name="escaped_value"`) to the currently open start tag. Sanitizes `name` to valid attribute identifier bytes and escapes `&`, `<`, `>`, `"`, `'` in `value`.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `html_attr_bool(h: HtmlBuilder, name: bytes) -> unit`

Appends a boolean HTML5 attribute (` disabled`, ` required`, ` checked`) to the currently open start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `html_attr_i64(h: HtmlBuilder, name: bytes, value: int) -> unit`

Appends a signed 64-bit integer attribute (` name="42"`) to the currently open start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `html_safe_href(url: bytes) -> bool`

Returns `true` iff `url` is safe for HTML `href`/`src`/`action` attributes: rejects ASCII control characters (`< 0x20` or `0x7F`), allows relative paths/queries/fragments without a scheme, and permits only explicit allowlisted schemes (`http:`, `https:`, `mailto:`, `tel:`, case-insensitive), rejecting `javascript:`, `vbscript:`, `data:`, and obfuscated variants.

| url | returns |
| --- | --- |
| "/orders/42" | true |
| "#section-1" | true |
| "?page=2" | true |
| "https://example.com/a?b=1" | true |
| "http://localhost:8080/health" | true |
| "mailto:hi@example.com" | true |
| "tel:+15551234567" | true |
| "HTTPS://EXAMPLE.COM" | true |
| "javascript:alert(1)" | false |
| "JaVaScRiPt:alert(1)" | false |
| "  javascript:alert(1)" | false |
| "data:text/html,<script>alert(1)</script>" | false |
| "vbscript:msgbox(1)" | false |
| "file:///etc/passwd" | false |
| "/ok\nSet-Cookie: bad" | false |

### `html_attr_href(h: HtmlBuilder, name: bytes, url: bytes) -> unit`

Appends a URL attribute (`href`, `src`, `action`, etc.) to the currently open start tag. If `html_safe_href(url)` is `true`, emits the HTML-escaped `url`; otherwise neutralizes the attribute value to `"#"`.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `html_text(h: HtmlBuilder, text: bytes) -> unit`

Closes any pending start tag (`>`) and appends HTML-escaped text (`&`, `<`, `>`, `"`, `'`).

- Returns `h.count >= old(h.count) and h.in_open_tag == 0 and h.depth == old(h.depth)`

### `html_i64(h: HtmlBuilder, value: int) -> unit`

Closes any pending start tag (`>`) and appends a signed 64-bit decimal integer.

- Returns `h.count >= old(h.count) and h.in_open_tag == 0 and h.depth == old(h.depth)`

### `html_raw_trusted(h: HtmlBuilder, raw_html: bytes) -> unit`

Explicit audited escape hatch: closes any pending start tag (`>`) and appends pre-verified raw HTML bytes verbatim.

- Returns `h.count >= old(h.count) and h.in_open_tag == 0 and h.depth == old(h.depth)`

### `html_close(h: HtmlBuilder, tag: bytes) -> unit`

Closes any pending start tag (`>`), emits the closing tag `</tag>`, and decrements nesting `depth` by 1.

- Given `h.depth > 0`
- Returns `h.count >= old(h.count) and h.in_open_tag == 0 and h.depth == old(h.depth) - 1`

### `html_finish(h: HtmlBuilder) -> bytes`

Finalizes a balanced HTML document or fragment (`depth == 0`), closing any trailing root void start tag (`>`) and returning an exact-length `bytes` copy.

- Given `h.depth == 0`
- Returns `h.in_open_tag == 0 and h.depth == 0 and len(result) == h.count`

### `html_escape(src: bytes) -> bytes`

Escapes `&`, `<`, `>`, `"`, and `'` in `src` into HTML character entities and returns the escaped bytes.

| src | returns |
| --- | --- |
| "" | "" |
| "hello world" | "hello world" |
| "<script>alert(\"x\" & 'y')</script>" | "&lt;script&gt;alert(&quot;x&quot; &amp; &#x27;y&#x27;)&lt;/script&gt;" |
