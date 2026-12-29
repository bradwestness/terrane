# site_client/main

Browser WebAssembly controller for `terrane.westness.cc` (`Only: alloc, dom`), replacing
`site-theme.js` and `docs-search.js` with a single Z3-verified `.wasm` module mounted by
`terrane.boot.mjs`.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `toggle_theme_name(current: bytes) -> bytes`

Toggles `"dark"` to `"light"` and any other theme value to `"dark"`.

- Returns `len(result) >= 4`

| current | returns |
| --- | --- |
| "dark" | "light" |
| "light" | "dark" |
| "" | "dark" |

### `score_doc(title: bytes, section: bytes, headings: bytes, text: bytes, query: bytes) -> int`

Scores a documentation entry against whitespace-separated search terms in `query` (case-insensitive):
`+12` per title hit, `+6` per headings hit, `+5` per section hit, and `+2` per body text hit.
Returns `0` if `query` is empty or any term fails to match across all four fields.

- Returns `result >= 0`

| title | section | headings | text | query | returns |
| --- | --- | --- | --- | --- | --- |
| "Slipform SSG" | "Guides" | "Modules Tarmac" | "Static sites" | "slipform" | 12 |
| "Slipform SSG" | "Guides" | "Modules Tarmac" | "Static sites" | "slipform missing" | 0 |
| "Slipform SSG" | "Guides" | "Modules Tarmac" | "Static sites" | "" | 0 |

### `make_snippet(text: bytes, term: bytes) -> bytes`

Extracts a UTF-8 safe ~115-byte excerpt from `text` around the first case-insensitive match of
`term`, adding leading/trailing `"…"` ellipses when clipped.

- Returns `len(result) >= 0`

| text | term | returns |
| --- | --- | --- |
| "" | "x" | "" |
| "Pure Terrane static site generator" | "terrane" | "Pure Terrane static site generator" |

### `render_empty_results() -> bytes`

Returns the empty-state search dropdown markup (`<div class="docs-search-empty">...</div>`).

- Returns `len(result) >= 16`

### `mount() -> unit`

Wires `#theme-toggle`, `#docs-menu-toggle`/`#docs-sidebar`, `.docs-copy-btn` clipboard copy
buttons, and `#docs-search-input`/`#docs-search-results` (lazy `search-index.json` fetch, ranked
scoring, XSS-escaped rendering, and `Cmd/Ctrl+K` / `Arrow` / `Enter` / `Escape` keyboard shortcuts).

- Unchecked: `browser DOM event listeners and fetch host FFI`
