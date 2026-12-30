# ext/slipform

**Slipform** — Pure-Terrane, Z3-verified Static Site Generator (SSG) building blocks designed to
compose directly with **Tarmac** (`views/*` compile-time verified `.html`, `.xml`, `.rss`, `.atom`,
and `.svg` templates) across docs portals, blogs, and project landing pages — zero Node.js, zero
Python, zero external template runtime.

Modules:
- `ext/slipform/highlight` (`Only: alloc`) — zero-dependency build-time syntax highlighter matching
  `editors/tree-sitter-terrane/queries/highlights.scm` (`.trn`, `.trn.v.md`, Tarmac/HTML/XML/SVG,
  `smt2`, `bash`/`powershell`, `json`, `sql`, `graphql`, `http`, `toml`/`yaml`/`ini`, `csharp`,
  `javascript`/`typescript`, `rust`, `cel`) plus in-place HTML `<pre class="... language-*"><code>`
  block highlighting.
- `ext/slipform/markdown` (`Only: alloc`) — CommonMark/GFM Markdown compiler (`h1`–`h6`, inline
  `![alt](src)` images, YAML/TOML frontmatter extraction, deduplicated heading anchor IDs,
  wikilinks, GFM tables, strikethrough `~~...~~`, task lists `- [x]`/`- [ ]`, GitHub/Obsidian
  `> [!NOTE]`/`[!TIP]`/`[!IMPORTANT]`/`[!WARNING]`/`[!CAUTION]` callouts with Lucide SVG icons,
  footnotes `[^1]` / `[^1]: ...`, fenced code blocks with syntax highlighting and copy controls,
  `md_render_doc_ex` mode flags, safe URL sanitization, and plain-text extraction).
- `ext/slipform/site_index` (`Only: alloc`) — collapsible `<details>` sidebar navigation parser
  (`_Sidebar.md`), prev/next pager metadata, on-this-page TOC renderer, RFC 8259 search-index JSON
  entry builder, deduplicated `sitemap.xml` URL injector, and build-time broken internal link /
  `#anchor` checker (`ssg_check_links`).
- `ext/slipform/blog` (`Only: alloc`) — pure blog-building helpers: TOML frontmatter array
  extraction, reading-time estimation, UTF-8 safe excerpt truncation, ISO-8601 date formatting &
  future-post comparison, component/shortcode attribute parsing, XML/JSON escaping, and Schema.org
  `BlogPosting`/`WebSite` JSON-LD generation.
- `ext/slipform/feed` (`Only: alloc`) — RSS 2.0 (`rss_feed_xml`) and RFC 4287 Atom 1.0
  (`atom_feed_xml`) feed builders, Z3-proved pagination (`paginate`, `pagination_nav_html`), and
  OpenGraph / Twitter Card / canonical SEO meta tag builder (`blog_og_meta`).
- `ext/slipform/media` (`Only: alloc, fs`) — reusable pure-Terrane responsive WebP image pipeline
  over `ext/image` (`media_build_responsive_webp`, `media_picture_html`) generating BLAKE3
  content-hashed `480w`/`960w`/`1600w` `.webp` variants and `<picture>`/`srcset` markup with
  intrinsic `width`/`height` dimensions.
- `ext/slipform/serve` (`Only: alloc, async, clock, fs, io, net, rng`) — pure-Terrane static site
  local dev preview server over `ext/http/app` (`slipform_serve`, `slipform_serve_listener`,
  `slipform_resolve_path`, `slipform_mime_type`) with clean URLs (`/posts/foo` ->
  `/posts/foo/index.html`), custom `404.html`, and optional live-reload injection.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/crypto` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `std/io` (allow: `alloc, io`)
- `std/text` (allow: `alloc`)
- `ext/image` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Guidance
- Combine `ext/slipform/{markdown,highlight,site_index,blog,feed}` (`Only: alloc`) with **Tarmac** `views/*.trn.html` templates (`@params`, `@extends`, `@slot`, `@yield`, `@raw`, `{{ expr }}`) to generate complete static sites from a standalone native Terrane binary (`Only: alloc, io, fs`).
- Opt into `ext/slipform/media` for pure-Terrane responsive WebP generation and `ext/slipform/serve` for local `--serve` preview without adding Node.js or external image tools.
