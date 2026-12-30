# ext/slipform/site_index

Pure, Z3-verified static site navigation, TOC, client-side search-index JSON, and `sitemap.xml`
builders (`ssg_render_sidebar_html`, `ssg_sidebar_nav_meta`, `ssg_render_toc_html`,
`ssg_search_entry_json`, `ssg_sitemap_append_urls`) powering zero-Node docs portals and SSG builds.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `ssg_render_toc_html(headings_tsv: bytes) -> bytes`

Renders an `<aside class="docs-toc">` on-this-page outline from `<level>\t<id>\t<text>\n` rows
(skipping empty headings or returning `""` when no `h2`/`h3` headings exist).

- Returns `len(result) >= 0`

| headings_tsv | returns |
| --- | --- |
| "" | "" |
| "2\tintro\tIntro\n" | "<aside class=\"docs-onpage\" aria-label=\"On this page\"><div class=\"docs-onpage-sticky\"><div class=\"docs-nav-title\">On this page</div><ul class=\"docs-onpage-list\"><li><a href=\"#intro\">Intro</a></li></ul></div></aside>" |

### `ssg_render_sidebar_html(sidebar_md: bytes, active_slug: bytes, known_pages_nl: bytes, repo_url: bytes) -> bytes`

Parses a `_Sidebar.md` navigation file (`### Section` headings and `- [[Label|Page]]` or
`- [Label](url)` bullets) and emits zero-JS collapsible `<details class="docs-nav-details">`
navigation HTML with the active page's section opened and the current page marked
`aria-current="page"`.

- Returns `len(result) >= 0`

| sidebar_md | active_slug | known_pages_nl | repo_url | returns |
| --- | --- | --- | --- | --- |
| "### Start\n- [[Home\|Home]]\n" | "Home" | "Home\n" | "" | "<div class=\"docs-nav-group docs-nav-static\"><div class=\"docs-nav-title\">Start</div><ul><li><a href=\"./\" class=\"active\" aria-current=\"page\">Home</a></li></ul></div>" |

### `ssg_sidebar_nav_meta(sidebar_md: bytes, active_slug: bytes, known_pages_nl: bytes) -> bytes`

Resolves the active page's sidebar section and adjacent Previous / Next page links, returning a
`\x1e`-delimited 5-field record:
`<section>\x1e<prev_label>\x1e<prev_href>\x1e<next_label>\x1e<next_href>`.

- Returns `len(result) >= 0`

| sidebar_md | active_slug | known_pages_nl | returns |
| --- | --- | --- | --- |
| "### Start\n- [[Home\|Home]]\n- [[Guide\|Guide]]\n" | "Home" | "Home\nGuide\n" | b"Start\x1e\x1e\x1eGuide\x1eGuide.html" |

### `ssg_search_entry_json(slug: bytes, href: bytes, title: bytes, section: bytes, headings_tsv: bytes, plain: bytes) -> bytes`

Serializes a single compact RFC 8259 JSON search-index entry
`{"slug":...,"href":...,"title":...,"section":...,"headings":[...],"text":...}` (capping
`headings` to 24 items and `text` to 2400 bytes) for zero-dependency client-side search.

- Returns `len(result) >= 0`

| slug | href | title | section | headings_tsv | plain | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "Home" | "./" | "Docs" | "Start" | "2\ta\tA\n" | "Hi" | "{\"slug\":\"Home\",\"href\":\"./\",\"title\":\"Docs\",\"section\":\"Start\",\"headings\":[\"A\"],\"text\":\"Hi\"}" |

### `ssg_sitemap_append_urls(sitemap_xml: bytes, urls_nl: bytes) -> bytes`

Appends deduplicated `<url><loc>...</loc></url>` entries from newline-delimited `urls_nl` before
`</urlset>` in `sitemap_xml` (skipping any URL already present in `sitemap_xml`).

- Returns `len(result) >= 0`

| sitemap_xml | urls_nl | returns |
| --- | --- | --- |
| "<urlset>\n</urlset>" | "https://example.com/a\n" | "<urlset>\n  <url>\n    <loc>https://example.com/a</loc>\n  </url>\n</urlset>" |
| "<urlset>\n  <url>\n    <loc>https://example.com/a</loc>\n  </url>\n</urlset>" | "https://example.com/a\n" | "<urlset>\n  <url>\n    <loc>https://example.com/a</loc>\n  </url>\n</urlset>" |

### `ssg_check_links(page_slug: bytes, html: bytes, known_pages_nl: bytes, known_anchors_tsv: bytes) -> bytes`

Audits internal `href="..."` attributes in rendered `html` for page `page_slug` against
newline-delimited `known_pages_nl` and tab-delimited `known_anchors_tsv` (`<slug>\t<anchor>\n`),
skipping external URLs (`http://`, `https://`, `mailto:`, `tel:`) and static asset extensions
(`.css`, `.js`, `.svg`, `.png`, `.jpg`, `.webp`, `.xml`, `.json`, `.ico`). Returns
newline-delimited broken link diagnostics (`<page_slug>: broken link '<href>'\n`) or `""` when all
internal links and `#anchor` fragments resolve cleanly.

- Returns `len(result) >= 0`

| page_slug | html | known_pages_nl | known_anchors_tsv | returns |
| --- | --- | --- | --- | --- |
| "Guide" | "<a href=\"#intro\">Hi</a><a href=\"Home.html\">Home</a>" | "Home\nGuide\n" | "Guide\tintro\n" | "" |
| "Guide" | "<a href=\"Missing.html\">Bad</a>" | "Home\nGuide\n" | "" | "Guide: broken link 'Missing.html'\n" |
| "Guide" | "<a href=\"#missing\">Bad</a>" | "Home\nGuide\n" | "Guide\tintro\n" | "Guide: broken link '#missing'\n" |
