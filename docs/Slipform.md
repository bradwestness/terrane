# Slipform — Static Site Generator (`ext/slipform`)

**Slipform** (`plates/ext/slipform/`) is Terrane's pure-Terrane, Z3-verified (`Only: alloc`) Static Site Generator library. It pairs directly with **[[Tarmac|Pave-Views-and-Templates]]** (`views/*` compile-time verified `.tmc.html`, `.tmc.xml`, `.tmc.rss`, `.tmc.atom`, and `.tmc.svg` templates, with backward compatibility for bare `views/*.html`) — the exact same view engine shared by [[Pave|Pave-Web-Framework]] and **Bitumen** (client-side Wasm SPAs on `ext/browser`).

Terrane dogfoods **Slipform** + **Tarmac** in [`site/builder/`](../site/builder/) to build and publish `terrane.westness.cc` (`46` Docs Portal guides, syntax-highlighted examples, `search-index.json`, `sitemap.xml`, and Interactive Workbench `presets.json`) from a standalone `~115 KB` native binary with zero Node.js and zero Python.

---

## Modules (`Only: alloc`)

| Module | Exports | Purpose |
| :--- | :--- | :--- |
| `ext/slipform/markdown` | `md_render_doc`, `md_record_field`, `md_render_inline`, `md_slugify`, `md_strip_inline`, `md_frontmatter_get`, `md_strip_frontmatter` | CommonMark/GFM Markdown -> HTML compiler with YAML (`---`) / TOML (`+++`) frontmatter, deduplicated heading anchor IDs, `[[Label\|Page]]` wikilinks, GFM tables, fenced syntax-highlighted code blocks, safe URL neutralization (`std/html/builder::html_safe_href`), and plain-text stripping. |
| `ext/slipform/highlight` | `highlight_code`, `highlight_html_blocks` | Zero-JS build-time syntax highlighter matching `editors/tree-sitter-terrane/queries/highlights.scm` and `editors/tree-sitter-tarmac/queries/highlights.scm` (`.trn`, `.trn.v.md`, `tarmac`/`html`/`xml`/`svg`, `smt2`, `bash`, `powershell`, `json`, `sql`, `graphql`, `http`, `toml`/`yaml`) plus in-place `<pre class="... language-*"><code>` static HTML rewriting. |
| `ext/slipform/site_index` | `ssg_render_sidebar_html`, `ssg_sidebar_nav_meta`, `ssg_render_toc_html`, `ssg_search_entry_json`, `ssg_sitemap_append_urls` | Zero-JS collapsible `<details>` sidebar parser (`_Sidebar.md`), Previous/Next pager metadata, on-this-page TOC renderer, compact RFC 8259 search-index JSON entry builder, and deduplicated `sitemap.xml` URL injector. |

---

## Composing Slipform with Tarmac Templates (`views/*.tmc.html`)

Because **Tarmac** compiles every `<plate>/views/*` template into a dependency-free `Only: alloc` module, Slipform sites reuse the exact same `@params`, `@extends`, `@slot`, `@yield`, `@include`, `@if`/`@else`/`@endif`, `@each`, `@raw`, `@asset`, `@svg`, and `{{ expr }}` syntax as Pave without depending on `ext/pave`:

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
<!-- views/page.tmc.html (Tarmac template) -->
<!-- @params title: bytes, section: bytes, body_html: raw, toc_html: raw -->
@extends('layouts/base.tmc.html')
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

## Real-World Reference: Terrane's Own Project Site

Inspect [`site/builder/`](../site/builder/) to see **Slipform** + **Tarmac** dogfooded end-to-end:
- [`site/builder/views/layouts/base.html`](../site/builder/views/layouts/base.html) + [`site/builder/views/docs_page.html`](../site/builder/views/docs_page.html) — compile-time verified Tarmac layout inheritance
- [`site/builder/main.trn.v.md`](../site/builder/main.trn.v.md) — compiles `docs/*.md`, writes `docs/*.html`, `docs/index.html`, `docs/search-index.json`, updates `sitemap.xml`, highlights static code blocks on `index.html`/`pave.html`/`weir.html`, and generates `presets.json`
- [`scripts/build-site.sh`](../scripts/build-site.sh) — compiles `site/builder` with `terrane build --native` and runs it to assemble `terrane.westness.cc`
