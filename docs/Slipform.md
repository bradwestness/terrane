# Slipform — Static Site Generator (`ext/slipform`)

**Slipform** (`plates/ext/slipform/`) is Terrane's pure-Terrane, Z3-verified (`Only: alloc`) Static Site Generator library. It pairs directly with **[[Tarmac|Pave-Views-and-Templates]]** (`views/*` compile-time verified `.trn.html`, `.trn.xml`, `.trn.rss`, `.trn.atom`, and `.trn.svg` templates) — the exact same view engine used by [[Pave|Pave-Web-Framework]].

Terrane dogfoods **Slipform** + **Tarmac** in [`site/builder/`](../site/builder/) to build and publish `terrane.westness.cc` (`46` Docs Portal guides, syntax-highlighted examples, `search-index.json`, `sitemap.xml`, and Interactive Workbench `presets.json`) from a standalone `~115 KB` native binary with zero Node.js and zero Python.

---

## Modules

| Module | Permissions | Exports | Purpose |
| :--- | :--- | :--- | :--- |
| `ext/slipform/markdown` | `Only: alloc` | `md_render_doc`, `md_render_doc_ex`, `md_record_field`, `md_render_inline`, `md_slugify`, `md_strip_inline`, `md_frontmatter_get`, `md_strip_frontmatter` | CommonMark/GFM Markdown -> HTML compiler (`h1`–`h6`, inline `![alt](src)` images, YAML `---` / TOML `+++` frontmatter, deduplicated heading anchor IDs, `[[Label\|Page]]` wikilinks, GFM tables, strikethrough `~~...~~`, task lists `- [x]`/`- [ ]`, GitHub/Obsidian `> [!NOTE]`..`[!CAUTION]` callouts with Lucide SVG icons, footnotes `[^1]` / `[^1]: ...`, fenced syntax-highlighted code blocks, `md_render_doc_ex` mode flags, `std/html/builder::html_safe_href` URL neutralization, and plain-text stripping). |
| `ext/slipform/highlight` | `Only: alloc` | `highlight_code`, `highlight_html_blocks` | Zero-JS build-time syntax highlighter matching `editors/tree-sitter-terrane/queries/highlights.scm` and `editors/tree-sitter-tarmac/queries/highlights.scm` (`.trn`, `.trn.v.md`, `tarmac`/`html`/`xml`/`svg`, `smt2`, `bash`/`powershell`, `json`, `sql`, `graphql`, `http`, `toml`/`yaml`/`ini`, `csharp`, `javascript`/`typescript`, `rust`, `cel`) plus in-place `<pre class="... language-*"><code>` static HTML rewriting. |
| `ext/slipform/site_index` | `Only: alloc` | `ssg_render_sidebar_html`, `ssg_sidebar_nav_meta`, `ssg_render_toc_html`, `ssg_search_entry_json`, `ssg_sitemap_append_urls`, `ssg_check_links` | Zero-JS collapsible `<details>` sidebar parser (`_Sidebar.md`), Previous/Next pager metadata, on-this-page TOC renderer, compact RFC 8259 search-index JSON entry builder, deduplicated `sitemap.xml` URL injector, and build-time broken internal link / `#anchor` checker. |
| `ext/slipform/blog` | `Only: alloc` | `toml_array_values`, `blog_reading_time`, `blog_truncate_excerpt`, `blog_format_date`, `blog_date_is_after`, `blog_component_attr`, `blog_xml_escape`, `blog_json_escape`, `blog_json_ld_post`, `blog_json_ld_site` | Pure blog-building helpers: TOML frontmatter array extraction, reading-time calculation, UTF-8 safe excerpt truncation, ISO-8601 date formatting & future-post comparison, shortcode/component attribute parsing, XML/JSON escaping, and Schema.org `BlogPosting` / `WebSite` JSON-LD generation. |
| `ext/slipform/feed` | `Only: alloc` | `feed_item_row`, `rss_feed_xml`, `atom_feed_xml`, `paginate`, `pagination_nav_html`, `blog_og_meta` | XML-escaped RSS 2.0 (RFC 2822 `<pubDate>`) and RFC 4287 Atom 1.0 feed builders, Z3-proved bounded pagination math + accessible `<nav class="pagination">` HTML, and OpenGraph / Twitter Card / canonical SEO meta tags. |
| `ext/slipform/media` | `Only: alloc, fs` | `media_build_responsive_webp`, `media_picture_html` | Reusable pure-Terrane responsive WebP image pipeline over `ext/image` generating SHA-256 content-hashed `480w`/`960w`/`1600w` `.webp` variants on disk (cached by source hash) and `<picture>`/`srcset` markup with exact intrinsic `width` and `height`. |
| `ext/slipform/serve` | `Only: alloc, async, clock, fs, io, net, rng` | `slipform_serve`, `slipform_serve_listener`, `slipform_resolve_path`, `slipform_mime_type` | Pure-Terrane local static site preview server over `ext/http/app` with traversal-safe clean URLs (`/posts/foo` -> `/posts/foo/index.html`), custom `404.html`, and optional live-reload polling (`/__slipform/stamp`). |

---

## Composing Slipform with Tarmac Templates (`views/*.trn.html`)

Because **Tarmac** compiles every `<plate>/views/*` template into a dependency-free `Only: alloc` module, Slipform sites reuse the exact same `@params`, `@extends`, `@slot`, `@yield`, `@include`, `@if`/`@else`/`@endif`, `@each`, `@raw`, `@asset`, `@svg`, `@theme`, and `{{ expr }}` syntax as Pave without depending on `ext/pave`:

```markdown
# my_site

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/slipform` (allow: `alloc`)

## Entrypoint
- `main`
```

```tarmac
<!-- views/page.trn.html (Tarmac template) -->
<!-- @params title: bytes, section: bytes, body_html: raw, toc_html: raw -->
@extends('layouts/base.trn.html')
@slot('title'){{ title }} — My Docs@endslot
@slot('content')
  <article>
    <p class="kicker">{{ section }}</p>
    <h1>{{ title }}</h1>
    <div class="prose">@raw(body_html)</div>
  </article>
  @raw(toc_html)
@endslot
```

Then compile and run natively with `terrane build my_site --native -o my-site-gen && ./my-site-gen dist`.

---

## Tarmac-Style Markdown Directives (`ext/slipform/blog`)

For structured content components inside Markdown posts (responsive figures, inline SVG diagrams,
standalone responsive images), Slipform adopts Tarmac's `@directive(...)` syntax rather than raw
HTML or mustache-angle-bracket shortcodes:

```markdown
@figure(filename="demo.png", alt="Build output", description="Optional caption", link="https://example.com")
@diagram(name="architecture.svg")
@image(src="/content/images/hero.jpg", alt="Hero banner", sizes="800px", loading="lazy")
```

Use `ext/slipform/blog::blog_component_attr(directive, "filename")` to parse named attributes
safely before passing expanded Markdown to `ext/slipform/markdown::md_render_doc_ex`.

---

## Real-World Reference: Terrane's Own Project Site

Inspect [`site/builder/`](../site/builder/) and [`site/client/`](../site/client/) to see **Slipform** + **Tarmac** + pure-Terrane browser WebAssembly dogfooded end-to-end:
- [`site/builder/views/layouts/base.trn.html`](../site/builder/views/layouts/base.trn.html) + [`site/builder/views/docs_page.trn.html`](../site/builder/views/docs_page.trn.html) — compile-time verified Tarmac layout inheritance
- [`site/builder/main.trn.v.md`](../site/builder/main.trn.v.md) — compiles `docs/*.md`, writes `docs/*.html`, `docs/index.html`, `docs/search-index.json`, `terrane.boot.mjs`, updates `sitemap.xml`, highlights static code blocks on `index.html`/`pave.html`/`weir.html`, and generates `presets.json`
- [`site/client/main.trn.v.md`](../site/client/main.trn.v.md) — `Only: alloc, dom` browser Wasm module (`~16 KB` linked `wasm/site_ui.wasm`) driving the theme toggle, Docs Portal mobile menu drawer, clipboard copy buttons, and keyboard-navigable docs search via `terrane.boot.mjs`
- [`scripts/build-site.sh`](../scripts/build-site.sh) — compiles `site/builder` (native) and `site/client` (`wasm/site_ui.wasm`) and assembles `terrane.westness.cc`
