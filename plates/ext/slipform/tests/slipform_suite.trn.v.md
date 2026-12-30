# ext/slipform/tests/slipform_suite

Unit tests for `ext/slipform/{highlight,markdown,site_index}` verifying `.trn` / `.trn.v.md` / `smt2` /
`bash` / `json` / `sql` / `graphql` / `http` syntax highlighting, static HTML
`<pre class="... language-*">` rewriting, CommonMark/GFM Markdown tables with wikilinks,
YAML/TOML frontmatter, safe URL neutralization, collapsible sidebar + prev/next pager, search
index JSON, and deduplicated `sitemap.xml` injection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)
- `ext/slipform` (allow: `alloc`)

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

### `test_blog_and_extra_languages() -> bool`

Verifies `csharp`/`javascript`/`rust`/`cel`/`ini` highlighting (`//` and `/* */` comments,
PascalCase types), `md_render_doc_ex` (`h1`–`h6`, `![alt](src)`, trusted HTML allowlist with
`<script>`/`<ArtistDto>` escaping, blog `.code-block`/`.table-wrapper` chrome, Lucide
`.heading-anchor`), and `ext/slipform/blog` helpers (`toml_array_values`, `blog_reading_time`,
`blog_truncate_excerpt`, `blog_format_date`, `blog_date_is_after`, `blog_component_attr`,
`blog_xml_escape`, `blog_json_ld_post`, `blog_json_ld_site`).

### `test_gfm_callouts_footnotes_tasks_and_links() -> bool`

Verifies GitHub/Obsidian callout blocks (`> [!NOTE]`, `> [!WARNING]`) with Lucide SVG icons,
strikethrough (`~~old~~`), GFM task lists (`- [x]` / `- [ ]`), footnotes (`[^1]` + `[^1]: ...`),
and build-time broken internal link / `#anchor` auditing (`ssg_check_links`).

### `test_feeds_pagination_and_og_meta() -> bool`

Verifies `ext/slipform/feed` (`feed_item_row`, `rss_feed_xml`, `atom_feed_xml`, `paginate`,
`pagination_nav_html`, `blog_og_meta`) for XML escaping, RFC 2822 / RFC 3339 timestamps, bounded
pagination ranges, accessible `<nav class="pagination">`, and OpenGraph/Twitter meta tags.
