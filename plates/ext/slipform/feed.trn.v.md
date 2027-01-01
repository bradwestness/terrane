# ext/slipform/feed

Pure, Z3-verified RSS 2.0 & RFC 4287 Atom 1.0 feed builders, bounded pagination math + accessible
HTML pager rendering, and OpenGraph / Twitter Card / canonical SEO meta tag builders (`Only: alloc`)
for Slipform static sites.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/slipform/blog` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Build feed item TSV rows with `feed_item_row(...)` and serialize to RSS 2.0 (`rss_feed_xml`) or Atom 1.0 (`atom_feed_xml`).
- Use `paginate` + `pagination_nav_html` for archive/tag pages and `blog_og_meta` inside your Tarmac `<head>` layout.

## Behavior

### `feed_item_row(title: bytes, url: bytes, date_iso: bytes, summary: bytes, author: bytes) -> bytes`

Formats one sanitized TSV feed item row (`<title>\t<url>\t<date_iso>\t<summary>\t<author>\n`,
replacing embedded tabs/CR/LF with spaces) ready for `rss_feed_xml` or `atom_feed_xml`.

- Returns `len(result) >= 5`

| title | url | date_iso | summary | author | returns |
| --- | --- | --- | --- | --- | --- |
| "Hello" | "https://ex.com/a" | "2026-04-01" | "Post" | "Brad" | "Hello\thttps://ex.com/a\t2026-04-01\tPost\tBrad\n" |

### `rss_feed_xml(site_title: bytes, site_url: bytes, site_desc: bytes, items_tsv: bytes) -> bytes`

Serializes `items_tsv` rows into a valid XML-escaped RSS 2.0 feed (`<rss version="2.0">`) with
RFC 2822 `<pubDate>` timestamps derived from `YYYY-MM-DD` ISO dates.

- Returns `len(result) >= 64`

### `atom_feed_xml(site_title: bytes, site_url: bytes, feed_url: bytes, updated_iso: bytes, items_tsv: bytes) -> bytes`

Serializes `items_tsv` rows into a valid XML-escaped RFC 4287 Atom 1.0 feed
(`<feed xmlns="http://www.w3.org/2005/Atom">`) with RFC 3339 `<updated>` timestamps.

- Returns `len(result) >= 64`

### `paginate(total_items: int, page: int, per_page: int) -> Pagination`

Computes clamped pagination bounds for `total_items` (`>= 0`, negative clamped to `0`), `page`
(1-indexed, clamped to `1..=total_pages`), and `per_page` (clamped to `1..=1000`), returning
`Pagination { page, per_page, total_items, total_pages, start_idx, end_idx, has_prev, has_next,
prev_page, next_page }`.

- Returns `result.per_page >= 1 and result.per_page <= 1000 and result.total_pages >= 1 and result.page >= 1 and result.page <= result.total_pages and result.start_idx >= 0 and result.start_idx <= result.end_idx and result.end_idx <= result.total_items`

### `pagination_nav_html(p: Pagination, base_path: bytes) -> bytes`

Renders an accessible `<nav class="pagination" aria-label="Pagination">` pager linking page `1` to
`<base_path>` and page `N > 1` to `<base_path>page/<N>/` (returns `""` when `p.total_pages <= 1`).

- Returns `(p.total_pages <= 1 implies len(result) == 0) and (p.total_pages > 1 implies len(result) >= 20)`

### `blog_og_meta(title: bytes, desc: bytes, url: bytes, site_name: bytes, image_url: bytes, og_type: bytes) -> bytes`

Renders XML/HTML-escaped OpenGraph (`og:title`, `og:description`, `og:url`, `og:site_name`,
`og:type`, optional `og:image`), Twitter Card (`twitter:card`, `twitter:title`,
`twitter:description`, optional `twitter:image`), and `<link rel="canonical">` tags for `<head>`.

- Returns `len(result) >= 32`
