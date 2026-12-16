# std/html/tests/html_suite

Native test suite verifying `std/html/builder` document construction, void elements,
XSS escaping in text and attributes, `html_safe_href` / `html_attr_href` URI neutralization,
integer rendering, and `html_raw_trusted`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)
- `std/core` (allow: `pure`)

## Limits
- Overflow: checked

## Tests

### `test_document_and_xss_escaping() -> bool`

Builds a full HTML5 document with doctype, void `<input>`, safe & unsafe `href` links, integer attributes, and XSS payload strings, asserting exact expected HTML bytes.

### `test_void_root_fragment() -> bool`

Verifies a root-level void element (`<input type="text" required>`) auto-closes cleanly on `html_finish`.
