# ext/cli/table

Pure (`Only: alloc`), Z3-verified CLI tabular output formatter supporting auto-aligned plain-text
tables, RFC 8259 JSON arrays of row objects (`--json`), and RFC 4180 CSV (`--csv`) from a single
`CliTable` definition.

## Constants
- `TABLE_MAX_COLS = 16`
- `TABLE_MAX_ROWS = 256`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `table_new(headers_tab: bytes) -> CliTable`
Creates a `CliTable` with tab-separated (`\t`) column headers (up to `TABLE_MAX_COLS` = `16`).
- Returns `0 <= result.col_count <= 16 and result.row_count == 0`

### `table_add_row(t: CliTable, cells_tab: bytes) -> bool`
Appends one tab-separated (`\t`) data row (up to `TABLE_MAX_ROWS` = `256` rows), updating column
widths automatically. Returns `false` if `t` is full or has `0` columns.
- Unchecked: `appends row bytes to StrBuf and updates column width buffer; covered by cli_suite`

### `table_render_text(t: CliTable) -> bytes`
Renders `t` as a left-aligned ASCII table with header separator dashes (`---`).
- Unchecked: `formats aligned multi-column text table; covered by cli_suite`

### `table_render_csv(t: CliTable) -> bytes`
Renders `t` as RFC 4180 CSV (quoting fields containing `,`, `"`, `\r`, or `\n` with `""` escaping).
- Unchecked: `formats RFC 4180 CSV; covered by cli_suite`

### `table_render_json(t: CliTable) -> bytes`
Renders `t` as a compact RFC 8259 JSON array of objects keyed by header names.
- Returns `len(result) >= 2`
- Unchecked: `formats RFC 8259 JSON array of row objects; covered by cli_suite`

### `table_render(t: CliTable, fmt: bytes) -> bytes`
Dispatches to `table_render_json` (`"json"`), `table_render_csv` (`"csv"`), or `table_render_text`
(default / `"text"`).
- Unchecked: `dispatches table renderer by format name; covered by cli_suite`
