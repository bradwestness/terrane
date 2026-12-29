# ext/blacktop/tests/blacktop_suite

Unit tests for `ext/blacktop/{highlight,markdown,site_index}` verifying `.trn` / `.trn.v.md` / `smt2` /
`bash` / `json` / `sql` / `graphql` / `http` syntax highlighting, static HTML
`<pre class="... language-*">` rewriting, CommonMark/GFM Markdown tables with wikilinks,
YAML/TOML frontmatter, safe URL neutralization, collapsible sidebar + prev/next pager, search
index JSON, and deduplicated `sitemap.xml` injection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)
- `ext/blacktop` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_highlight_languages() -> bool`

Verifies `.trn`, `.trn.v.md`, `smt2`, `bash`, `json`, `sql`, `graphql`, and `http` highlighting
plus zero double-escaping, shell command-position URL safety, and static HTML block rewriting.

### `test_markdown_and_frontmatter() -> bool`

Verifies frontmatter extraction/stripping, heading slug deduplication, GFM tables with
`[[Label|Page]]` wikilinks, fenced code blocks with copy button + syntax highlighting, and XSS
neutralization of `javascript:` URLs.

### `test_sidebar_search_and_sitemap() -> bool`

Verifies `_Sidebar.md` collapsible `<details>` rendering, prev/next pager resolution, TOC
rendering, RFC 8259 search-index JSON formatting, and deduplicated `sitemap.xml` URL injection.
