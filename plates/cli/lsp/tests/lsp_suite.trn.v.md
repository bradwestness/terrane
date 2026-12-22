# cli/lsp/tests/lsp_suite

Native Terrane test suite for `cli/lsp/proto` and `cli/lsp/index` covering LSP `Content-Length`
framing, `file://` URI/path codecs (POSIX & Windows), VerifiedMark contract hover extraction,
`(use ... as ...)` resolution, `.trn` definition lookup, Pave `views/*` `@asset`/`@svg`/`@params`
inspection, and LSP `DocumentSymbol[]` serialization.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `cli/lsp` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_lsp_framing_and_uris() -> bool`

Verifies `lsp_frame`, `lsp_parse_content_length`, `lsp_uri_to_path`, `lsp_path_to_uri`, and `lsp_file_kind`.

### `test_lsp_hover_and_symbols() -> bool`

Verifies VerifiedMark contract hover extraction, `(use ... as ...)` alias resolution, `.trn` definition lines, Pave `@asset`/`@svg`/`{{ param }}` lookups, and `DocumentSymbol[]` JSON output.
