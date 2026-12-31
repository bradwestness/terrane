# ext/cli/tests/cli_suite

Offline unit test suite verifying `ext/cli/table` (aligned text, RFC 8259 JSON, RFC 4180 CSV),
`ext/cli/ui` (`progress_render`, `spinner_frame`), and `ext/cli/complete` (`bash`, `zsh`, `fish`,
and `powershell` completion generation).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cli/table` (allow: `alloc`)
- `ext/cli/ui` (allow: `alloc`)
- `ext/cli/complete` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_table_text_csv_and_json() -> bool`
Verifies `CliTable` column alignment, RFC 4180 CSV quoting, RFC 8259 JSON serialization, and
`table_render` format switching.

### `test_progress_spinner_and_completions() -> bool`
Verifies `progress_render`, `spinner_frame`, and `comp_generate` across `bash`, `zsh`, `fish`, and
`powershell`.
