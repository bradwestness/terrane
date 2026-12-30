# ext/pave/forms

Structured `FormErrors` validation (`422 Unprocessable Entity` HTML and RFC 9457
`application/problem+json` field errors) and reusable zero-copy streaming RFC 7578
`multipart/form-data` parser (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Use `errors_new` + `validate_required` / `validate_len` / `validate_email` / `validate_int_range` and emit inline `422` HTML (`errors_render_html`) or RFC 9457 JSON (`errors_render_problem_json`).
- Use `form_multipart_boundary` + `multipart_next` / `multipart_file` for zero-copy streaming file uploads.

## Behavior

### `errors_new() -> FormErrors`

Creates an empty `FormErrors` collector (`count == 0`).

- Returns `result.count == 0`

### `errors_add(e: FormErrors, field: bytes, msg: bytes) -> unit`

Appends a validation error `(field, msg)` to `e` (sanitizing embedded NUL/newline bytes).

- Unchecked: `appends sanitized field/msg record into FormErrors StrBuf`

### `errors_count(e: FormErrors) -> int`

Returns the total number of validation errors recorded in `e`.

- Returns `result == e.count`

### `errors_has_any(e: FormErrors) -> bool`

Returns `true` iff at least one validation error has been recorded in `e`.

- Returns `result == (e.count > 0)`

### `errors_has_field(e: FormErrors, field: bytes) -> bool`

Returns `true` iff `e` contains at least one error for `field`.

- Unchecked: `scans FormErrors StrBuf records for matching field name`

### `errors_first(e: FormErrors, field: bytes) -> bytes`

Returns the first error message recorded for `field`, or empty bytes if none.

- Unchecked: `scans FormErrors StrBuf records for first message matching field`

### `errors_render_html(e: FormErrors) -> bytes`

Renders all errors in `e` as an XSS-escaped `<ul class="pave-errors" role="alert">...</ul>`
fragment (or empty bytes when `e` has no errors).

- Returns `(e.count > 0 and len(result) > 0) or (e.count <= 0 and len(result) == 0)`

### `errors_render_problem_json(e: FormErrors, title: bytes) -> bytes`

Renders all errors in `e` as an RFC 9457 `application/problem+json` `422` payload containing
`type`, `title`, `status`, and per-field `errors` object.

- Returns `len(result) >= 2`

### `validate_required(e: FormErrors, field: bytes, val: bytes, msg: bytes) -> bool`

Checks that `val` contains at least one non-ASCII-whitespace byte; records `(field, msg)` in `e`
and returns `false` otherwise.

- Unchecked: `validates non-whitespace input and appends error into FormErrors on failure`

### `validate_len(e: FormErrors, field: bytes, val: bytes, min_len: int, max_len: int, msg: bytes) -> bool`

Checks that `min_len <= len(val) <= max_len`; records `(field, msg)` in `e` and returns `false`
otherwise.

- Returns `result == (len(val) >= min_len and len(val) <= max_len)`

### `validate_email(e: FormErrors, field: bytes, val: bytes, msg: bytes) -> bool`

Checks that `val` is a syntactically valid email address (`local@domain.tld`, no whitespace or
control bytes, `<= 254` bytes); records `(field, msg)` in `e` and returns `false` otherwise.

- Unchecked: `validates RFC email syntax and appends error into FormErrors on failure`

### `validate_int_range(e: FormErrors, field: bytes, raw: bytes, lo: int, hi: int, msg: bytes) -> bool`

Checks that `raw` parses strictly as a signed base-10 integer within `[lo, hi]`; records
`(field, msg)` in `e` and returns `false` otherwise.

- Unchecked: `parses strict base-10 integer range and appends error into FormErrors on failure`

### `form_multipart_boundary(content_type: bytes) -> bytes`

Extracts the `boundary` parameter from a `multipart/form-data; boundary=...` `Content-Type` header
value (case-insensitive, supporting optional quotes and trailing parameters), or returns empty
bytes if invalid or absent.

| content_type | returns |
| --- | --- |
| "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxk" | "----WebKitFormBoundary7MA4YWxk" |
| "Multipart/Form-Data; charset=utf-8; Boundary=\"abc-123\"" | "abc-123" |
| "application/x-www-form-urlencoded" | "" |
| "multipart/form-data; boundary=" | "" |

### `multipart_next(body: bytes, boundary: bytes, cursor: buf) -> MultipartPart`

Streaming RFC 7578 `multipart/form-data` iterator. Starting from `cursor[0]`, advances to the next
part delimited by `--<boundary>`, parses `Content-Disposition` (`name`, optional `filename`) and
`Content-Type`, updates `cursor[0]`, and returns zero-copy `(data_off, data_len)` slice bounds into
`body` (`ok == true`), or `ok == false` at end-of-stream (`--<boundary>--`).

- Given `len(cursor) >= 1`
- Unchecked: `streaming cursor iterator returning MultipartPart struct over RFC 7578 body`

### `multipart_part_bytes(body: bytes, part: MultipartPart) -> bytes`

Returns a zero-copy `subslice_bytes` view of `part`'s payload bytes inside `body`, or empty bytes
if `!part.ok`.

- Unchecked: `returns zero-copy subslice_bytes view of MultipartPart payload`

### `multipart_field(body: bytes, boundary: bytes, name: bytes) -> bytes`

Scans a `multipart/form-data` body for the first part matching `name` and returns its zero-copy
payload slice (or empty bytes if absent).

| body | boundary | name | returns |
| --- | --- | --- | --- |
| "--B\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nHello\r\n--B--\r\n" | "B" | "title" | "Hello" |
| "--B\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nHello\r\n--B--\r\n" | "B" | "missing" | "" |

### `multipart_file(body: bytes, boundary: bytes, name: bytes) -> MultipartPart`

Scans a `multipart/form-data` body for the first part matching `name` and returns its
`MultipartPart` metadata (`filename`, `content_type`, `data_off`, `data_len`, `ok`).

- Unchecked: `scans multipart/form-data body returning MultipartPart metadata struct`

### `trim_ascii(s: bytes) -> bytes`

Returns a zero-copy subslice of `s` with leading and trailing ASCII whitespace (` `, `\t`, `\r`,
`\n`) stripped.

| s | returns |
| --- | --- |
| "  hello  " | "hello" |
| "\t\r\nhi\n" | "hi" |
| "   " | "" |
| "" | "" |

### `form_bool(raw: bytes) -> bool`

Parses an HTML form / query / JSON boolean value (`"true"`, `"1"`, `"on"`, `"yes"` case-insensitively
after trimming ASCII whitespace -> `true`; everything else -> `false`).

| raw | returns |
| --- | --- |
| "true" | true |
| "ON" | true |
| "1" | true |
| "yes" | true |
| "false" | false |
| "0" | false |
| "" | false |

### `validate_url(e: FormErrors, field: bytes, val: bytes, msg: bytes) -> bool`

Checks that `val` is a syntactically valid `http://` or `https://` URL with a non-empty host, no
ASCII whitespace or control bytes, and length `<= 2048`; records `(field, msg)` in `e` and returns
`false` otherwise.

- Unchecked: `validates http/https URL syntax and appends error into FormErrors on failure`

### `validate_one_of(e: FormErrors, field: bytes, val: bytes, allowed_csv: bytes, msg: bytes) -> bool`

Checks that `val` matches one of the comma-separated tokens in `allowed_csv` (trimming ASCII spaces
around each token); records `(field, msg)` in `e` and returns `false` otherwise.

- Unchecked: `matches value against comma-separated allowlist and appends error on failure`

### `errors_render_field_html(e: FormErrors, field: bytes) -> bytes`

Renders the first error recorded for `field` as an XSS-escaped
`<small id="err-<field>" class="pave-field-error" role="alert">...</small>` fragment, or empty
bytes if `field` has no error.

- Unchecked: `renders XSS-escaped per-field error HTML fragment from FormErrors`

### `field_invalid_attrs(e: FormErrors, field: bytes) -> bytes`

Returns ` aria-invalid="true" aria-describedby="err-<field>"` (sanitizing `field` to safe HTML id
characters) when `field` has an error in `e`, or empty bytes when valid.

- Unchecked: `renders ARIA invalid attribute fragment for form field from FormErrors`

### `field_checked_attr(v: bool) -> bytes`

Returns `" checked"` when `v` is `true` or `""` when `false`.

| v | returns |
| --- | --- |
| true | " checked" |
| false | "" |

### `field_selected_attr(v: bool) -> bytes`

Returns `" selected"` when `v` is `true` or `""` when `false`.

| v | returns |
| --- | --- |
| true | " selected" |
| false | "" |
