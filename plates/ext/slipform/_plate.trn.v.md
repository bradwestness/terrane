# ext/slipform

**Slipform** — Pure-Terrane, Z3-verified Static Site Generator (SSG) building blocks designed to
compose directly with **Tarmac** (`views/*` compile-time verified `.html`, `.xml`, `.rss`, `.atom`,
and `.svg` templates) across docs portals, blogs, and project landing pages — zero Node.js, zero
Python, zero external template runtime.

Modules:
- `ext/slipform/highlight` — zero-dependency build-time syntax highlighter matching
  `editors/tree-sitter-terrane/queries/highlights.scm` (`.trn`, `.trn.v.md`, Tarmac/HTML/XML/SVG,
  `smt2`, `bash`/`powershell`, `json`, `sql`, `graphql`, `http`, `toml`/`yaml`/`ini`, `csharp`,
  `javascript`/`typescript`, `rust`, `cel`) plus in-place HTML `<pre class="... language-*"><code>`
  block highlighting.
- `ext/slipform/markdown` — CommonMark/GFM Markdown compiler (`h1`–`h6`, inline `![alt](src)`
  images, YAML/TOML frontmatter extraction, deduplicated heading anchor IDs, wikilinks, GFM tables,
  fenced code blocks with syntax highlighting and copy controls, `md_render_doc_ex` mode flags for
  docs vs blog chrome and trusted author HTML, safe URL sanitization, and plain-text extraction).
- `ext/slipform/site_index` — collapsible `<details>` sidebar navigation parser (`_Sidebar.md`),
  prev/next pager metadata, on-this-page TOC renderer, RFC 8259 search-index JSON entry builder,
  and deduplicated `sitemap.xml` URL injector.
- `ext/slipform/blog` — pure blog-building helpers: TOML frontmatter array extraction, reading-time
  estimation, UTF-8 safe excerpt truncation, ISO-8601 date formatting & future-post comparison,
  component/shortcode attribute parsing, XML/JSON escaping, and Schema.org `BlogPosting`/`WebSite`
  JSON-LD generation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Guidance
- Combine `ext/slipform/{markdown,highlight,site_index}` with **Tarmac** `views/*.html` templates
  (`@params`, `@extends`, `@slot`, `@yield`, `@raw`, `{{ expr }}`) to generate complete static
  sites from a standalone native Terrane binary (`Only: alloc, io, fs`).
