# ext/ssg

Pure-Terrane, Z3-verified Static Site Generator (SSG) building blocks designed to compose
directly with Terrane's compile-time verified `views/*` templates (`.html`, `.xml`, `.rss`,
`.atom`) across docs portals, blogs, and project landing pages — zero Node.js, zero Python,
zero external template runtime.

Modules:
- `ext/ssg/highlight` — zero-dependency build-time syntax highlighter matching
  `editors/tree-sitter-terrane/queries/highlights.scm` (`.trn`, `.trn.v.md`, `smt2`, `bash`,
  `powershell`, `json`, `sql`, `graphql`, `http`, `toml`/`yaml`) plus in-place HTML
  `<pre class="... language-*"><code>` block highlighting.
- `ext/ssg/markdown` — CommonMark/GFM Markdown compiler with YAML/TOML frontmatter extraction,
  deduplicated heading anchor IDs, wikilinks (`[[Label|Page]]`), GFM tables, fenced code blocks
  with syntax highlighting and copy controls, safe URL sanitization (`std/html/builder`), and
  plain-text extraction.
- `ext/ssg/site_index` — collapsible `<details>` sidebar navigation parser (`_Sidebar.md`),
  prev/next pager metadata, on-this-page TOC renderer, RFC 8259 search-index JSON entry builder,
  and deduplicated `sitemap.xml` URL injector.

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
- Combine `ext/ssg/{markdown,highlight,site_index}` with Plate `views/*.html` templates
  (`@params`, `@extends`, `@slot`, `@yield`, `@raw`, `{{ expr }}`) to generate complete static
  sites from a standalone native Terrane binary (`Only: alloc, io, fs`).
