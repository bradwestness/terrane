# cli/lsp/proto

LSP `Content-Length` framing, `file://` URI/path conversion, file-kind classification, and
JSON-RPC 2.0 response/notification builders built on `std/json/builder`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `lsp_parse_content_length(headers: bytes) -> int`

Parses the case-insensitive `Content-Length: <N>` header from an LSP header block, returning `N` (`0 <= N <= 16777216`) or `-1` if missing or invalid.

| headers | returns |
| --- | --- |
| "Content-Length: 42\r\n" | 42 |
| "content-length: 128\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n" | 128 |
| "X-Other: 1\r\n" | -1 |

### `lsp_frame(body: bytes) -> bytes`

Wraps a UTF-8 JSON-RPC body in a standard `Content-Length: <len>\r\n\r\n<body>` LSP wire frame.

| body | returns |
| --- | --- |
| "{}" | "Content-Length: 2\r\n\r\n{}" |

### `lsp_uri_to_path(uri: bytes) -> bytes`

Converts a `file://` URI (percent-decoding `%XX` escapes and normalizing Windows `/C:/...` drive prefixes) to a local filesystem path.

| uri | returns |
| --- | --- |
| "file:///tmp/demo/main.trn" | "/tmp/demo/main.trn" |
| "file:///tmp/my%20app/a.trn.v.md" | "/tmp/my app/a.trn.v.md" |
| "file:///C:/work/a.trn" | "C:/work/a.trn" |

### `lsp_path_to_uri(path: bytes) -> bytes`

Converts a local filesystem path (POSIX `/...` or Windows `C:\...`) to a canonical `file://` URI.

| path | returns |
| --- | --- |
| "/tmp/demo/main.trn" | "file:///tmp/demo/main.trn" |
| "/tmp/my app/a.trn" | "file:///tmp/my%20app/a.trn" |
| "C:\\work\\a.trn" | "file:///C:/work/a.trn" |

### `lsp_file_kind(path: bytes) -> int`

Classifies a document path: `1` = `.trn.v.md`, `2` = `.trn`, `3` = Tarmac view template (`.tmc.html`/`.tmc.xml`/`.tmc.rss`/`.tmc.atom`/`.tmc.svg`/`.tmc.txt`/`.tmc.md`/`.tmc.json`, or legacy `views/*` `.html`/`.xml`/`.rss`/`.atom`/`.svg`/`.txt`/`.md`/`.json`), `0` = other.

- Returns `0 <= result <= 3`

| path | returns |
| --- | --- |
| "plates/std/math/float.trn.v.md" | 1 |
| "plates/std/math/.trn/float.trn" | 2 |
| "site/builder/views/docs_page.tmc.html" | 3 |
| "templates/card.tmc.svg" | 3 |
| "examples/peercall/views/index.html" | 3 |
| "site/index.html" | 0 |
| "README.md" | 0 |

### `lsp_initialize_result(id_raw: bytes, version: bytes) -> bytes`

Builds the JSON-RPC 2.0 `initialize` response advertising Full text sync, hover, go-to-definition, and document symbols.

### `lsp_null_result(id_raw: bytes) -> bytes`

Builds a `{"jsonrpc":"2.0","id":<id_raw>,"result":null}` response.

### `lsp_error_result(id_raw: bytes, code: int, msg: bytes) -> bytes`

Builds a JSON-RPC 2.0 error response with numeric `code` and escaped `msg`.

### `lsp_raw_result(id_raw: bytes, raw_json: bytes) -> bytes`

Builds a `{"jsonrpc":"2.0","id":<id_raw>,"result":<raw_json>}` response.

### `lsp_diag_item(line0: int, col0: int, end_col0: int, severity: int, code: bytes, msg: bytes) -> bytes`

Serializes a single LSP `Diagnostic` JSON object (`source: "terrane"`).

### `lsp_publish_diagnostics(uri: bytes, diags_json_array: bytes) -> bytes`

Builds a `textDocument/publishDiagnostics` JSON-RPC 2.0 notification for `uri` and pre-serialized JSON array `diags_json_array`.

### `lsp_hover_result(id_raw: bytes, markdown: bytes) -> bytes`

Builds a `textDocument/hover` response with `MarkupContent` (`kind: "markdown"`), or `result: null` if `markdown` is empty.

### `lsp_location_result(id_raw: bytes, uri: bytes, line0: int, col0: int, end_col0: int) -> bytes`

Builds a `textDocument/definition` response pointing to `Location { uri, range }`.
