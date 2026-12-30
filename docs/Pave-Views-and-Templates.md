# Tarmac — Views, Layouts & Templates (`views/*`)

**Tarmac** is Terrane's unified, compile-time verified view & template engine shared across **[[Pave|Pave-Web-Framework]]** (Web · Desktop · Mobile) and **[[Slipform|Slipform]]** (`ext/slipform` Static Site Generator).

Any Tarmac template placed in `<plate>/views/` with a compound `.trn.<ext>` extension (`.trn.html`, `.trn.xml`, `.trn.rss`, `.trn.atom`, `.trn.svg`, `.trn.txt`, `.trn.md`, `.trn.json`) is automatically compiled at build time into a **dependency-free, `Only: alloc`, Z3-verified** Terrane module `<plate>/views/<name>` exporting:

- `render(p0, p1, ...) -> bytes`
- `render_into(dst: bytes, cursor: buf, p0, p1, ...) -> bytes` (zero-copy append into an existing byte buffer)

> **Why `.trn.html`?** Just like `.trn.v.md` distinguishes human-authored VerifiedMark specs from plain Markdown, `.trn.<ext>` distinguishes Tarmac templates from plain static HTML/XML/SVG files so **Tree-sitter (`editors/tree-sitter-tarmac/`)**, **VS Code (`editors/terrane-vscode/`)**, **GitHub Linguist**, and **`terrane lsp`** attach unambiguously without hijacking static `.html` pages. `views/notes.trn.html` compiles directly to `<plate>/views/notes`.

Because compiled Tarmac views require **only `alloc`** and have zero dependency on `ext/pave`, the exact same template syntax works seamlessly across Terrane web and static-site architectures:

- **Pave (`ext/pave`):** Server-rendered HTML responses, HATEOAS partials, SSE fragments, and desktop/mobile WebViews.
- **Slipform (`ext/slipform`):** Build-time static HTML docs portals, blogs, `sitemap.xml`, and RSS/Atom feeds (dogfooded by Terrane's own [`site/builder/`](../site/builder/)).
- **Browser Wasm (`ext/browser`):** Client-side `Only: alloc, dom` modules rendering typed HTML fragments directly into the browser DOM via `ext/browser/dom`.

Because Tarmac templates compile down to verified `.trn` code, **HTML tag balance, attribute quoting, URL scheme safety, `@include` path confinement, `@asset` existence, and `@svg` script rejection are all verified at compile time**—before your server, static site generator, or browser binary ever runs.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Typed Parameters (`@params`) & Auto-Escaping

Declare template inputs on the first line using `<!-- @params ... -->`:

```tarmac
<!-- @params title: bytes, count: int, pinned: bool, body_html: raw -->
<article class="card">
  <h2>{{ title }} ({{ count }})</h2>
  @if (pinned)
  <span class="badge">Pinned</span>
  @endif
  <div class="content">@raw(body_html)</div>
</article>
```

| Type | Passing from `.trn` | Escaping Behavior |
| :--- | :--- | :--- |
| `bytes` / `string` | `bytes` | Context-aware auto-escaped (`&`, `<`, `>`, `"`, `'`). Inside URL attributes (`href`, `src`, `action`, `pave-get`, `pave-post`, `pave-put`, `pave-patch`, `pave-delete`, `pave-sse`, `pave-push-url`), unsafe schemes like `javascript:` or `data:` are neutralized automatically. |
| `int` / `i64` | `i64` | Formatted as signed base-10 ASCII with zero intermediate allocation. |
| `bool` | `bool` | Used directly in `@if`, `@elseif`, `@checked`, and `@selected` expressions. |
| `raw` | `bytes` | Spliced verbatim via `@raw(param)` for composing outputs of other compiled views or verified `HtmlBuilder` fragments. |
| `ModelName` | `<plate>/models::ModelName` | Typed struct declared in `_plate.trn.v.md` `## Models`. Supports compile-time checked field access (`{{ form.title }}`, `{{ form.priority }}`, `@if (form.pinned)`) and `@json(form)`. |
| `ModelName[]` | `<plate>/models::ModelNameList` | Struct-of-Arrays typed list from `## Models`. Iterate directly with `@each (item in items)` (binding `item` as `ModelName`) and check length with `len(items)`. |
| `FormErrors` | `ext/pave/forms::FormErrors` | Per-field validation error bag paired with `@error(errors, 'field')`, `@invalid(errors, 'field')`, `@if (errors)`, and `len(errors)`. |

### Expressions, `@elseif`, Form Directives & `@json`

- **Comparisons & boolean logic** inside `@if (...)`, `@elseif (...)`, `@checked(...)`, and `@selected(...)`: `==`, `!=`, `<`, `<=`, `>`, `>=`, `&&`, `||`, `!`, `len(var)`, `len(model.field)`, dot field access (`form.category == 'ideas'`), and string/integer/bool literals — all type-checked at compile time.
- **Accessible form helpers:**
  - `@error(errors, 'title')` -> renders `<small id="err-title" class="pave-field-error" role="alert">...</small>` when `title` has an error (empty otherwise).
  - `@invalid(errors, 'title')` -> renders ` aria-invalid="true" aria-describedby="err-title"` when `title` has an error.
  - `@checked(form.pinned)` / `@selected(form.category == 'work')` -> conditionally emits ` checked` / ` selected`.
- **XSS-safe JSON embedding:** `@json(val)` serializes `bytes`, `int`, `bool`, or declared `ModelName` structs into RFC 8259 JSON escaping `<`, `>`, and `&` (`\u003c`, `\u003e`, `\u0026`) so it is safe inside `<script>` tags and `data-*` attributes.

> **Compile-time safety:** Calling `{{ param }}` inside an unclosed attribute, mismatching `<div>...</span>`, or leaving an unclosed tag inside a branch fails `terrane verify` with the exact template file and position.

---

## 2. Layout Inheritance (`@extends`, `@slot`, `@yield`)

Share a base HTML document across all pages without duplicating `<head>`, navigation, or footers. Layouts support up to **4 inheritance levels** and optional default fallbacks on `@yield`:

**`views/layout.trn.html`**
```tarmac
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>@yield('title', 'My Pave App')</title>
  <link rel="stylesheet" href="@asset('app.css')">
</head>
<body pave-boost="true">
  @include('nav.trn.html')
  <main id="main">@yield('body')</main>
  <footer>@yield('footer', 'Built with Pave')</footer>
</body>
</html>
```

**`views/nav.trn.html`**
```tarmac
<nav class="top-nav">
  <a href="/">Home</a>
  <a href="/notes">Notes</a>
</nav>
```

**`views/notes.trn.html`**
```tarmac
<!-- @params title: bytes, items: bytes, is_empty: bool -->
@extends('layout.trn.html')
@slot('title'){{ title }} — Notes@endslot
@slot('body')
<section>
  <h1>{{ title }}</h1>
  @if (is_empty)
  <p class="empty">No notes yet.</p>
  @else
  <ul>
  @each (item in items)
    <li>{{ item }}</li>
  @endeach
  </ul>
  @endif
</section>
@endslot
```

Calling `views/notes` from `.trn`:
<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use my_app/views/notes as v_notes)

(let html (call v_notes::render "Inbox" "Buy milk\nShip Pave" false))
(do (call app::res_html res 200 html))
```

</details>

Notice what happened automatically:
1. `@extends('layout.trn.html')` expanded `layout.trn.html`, injecting `@slot('title')` and `@slot('body')` into `@yield(...)` and using `'Built with Pave'` for the unprovided `@yield('footer', ...)`.
2. `@include('nav.trn.html')` inlined `views/nav.trn.html` at compile time (and rejects any `../` or absolute path traversal at compile time).
3. `@each (item in items)` iterated each newline-delimited entry in `items`, auto-escaping every `{{ item }}` against XSS and verifying balanced `<li>...</li>` tags.

---

## 3. Partials (`@include`), Components (`@component`) & Loops (`@each`)

### `@include('partial.trn.html'[, k=v, ...])`
- Resolves relative to `<plate>/views/` (up to 8 expansion passes, allowing partials to include sub-partials).
- Accepts optional `key=value` props (string literals like `label='Pinned'` or caller expressions like `title=form.title`) substituted into `{{ key }}` and directive expressions before compile-time escaping and HTML balance checking.
- Rejects `..`, leading `/`, `\`, or NUL bytes at compile time.

### `@component('components/card.trn.html'[, k=v, ...]) ... @endcomponent`
- Wraps reusable markup around a body slot: the component template receives `@yield('slot')` (or `@yield('default')`) populated with the caller's inner body plus any `key=value` props, and supports arbitrary nesting up to 8 passes.

### `@each (item in items) ... @endeach`
- **Typed lists (`ModelName[]`):** Iterates a `## Models` `ModelNameList` via `list_len_<M>` / `list_get_<M>`, binding `item` as a compile-time typed `ModelName` struct so `{{ item.title }}`, `@if (item.pinned)`, and `{{ item.priority }}` work directly with zero string packing.
- **Newline-delimited `bytes`:** Also iterates `\n`-separated non-empty slices of any `bytes` parameter `items` (up to 4 nested loops).
- HTML tag balance is verified statically across every loop body.

---

## 4. Compile-Time Asset, SVG, Theme & Browser Wasm Directives

| Directive | What It Does at Compile Time |
| :--- | :--- |
| `@asset('app.css')` | Folds to the BLAKE3-fingerprinted URL (e.g. `/static/app.a1b2c3d4.css`). Fails build if `assets/app.css` does not exist. |
| `@svg('icons/check.svg')` | Inlines the SVG markup directly into the template after rejecting any `<script>` or event-handler hazards. |
| `@theme()` / `@theme('key')` / `@theme('key', '#light', '#dark')` | Emits `<meta name="color-scheme" content="light dark">`, optional light/dark `<meta name="theme-color" media="(prefers-color-scheme: ...)">`, and the canonical zero-FOUC `<script>` that sets `<html data-theme="light\|dark">` from `localStorage` before first paint (validating `key` and `#hex` colors at compile time; `.trn.html` only). Pairs with `ext/browser/ux::mount_theme_toggle` and `ext/browser/bridge::theme_init_csp_hash` (strict CSP without `'unsafe-inline'`). |
| `@wasm('app')` | Compiles `client/app.trn.v.md` (`Only: alloc, dom`), bundles `app.<h8>.wasm` + `terrane.boot.<h8>.mjs` into `assets`, and emits a strict-CSP `<script type="module" ...>` tag. |
| `@wasm('app', bridge='MyBridge.create', opts='{"fps":60}')` | Same as `@wasm('app')`, wiring a validated dotted JS bridge factory and JSON options string. |

> **Zero-JS SSR Cookie Mode (Pave):** Dynamic Pave servers can skip even the pre-paint `<script>` by reading `ext/pave/page::theme_from_cookie(req_headers, "theme")` and rendering `<html data-theme="{{ theme }}">` server-side, persisting toggles via `ext/pave/page::set_theme_cookie(resp, "theme", next)`.

---

## 5. Programmatic HTML with `HtmlBuilder` & `ext/pave/attrs`

When building dynamic fragments in `.trn` (e.g. inside helper libraries or custom form components), use `std/html/builder::HtmlBuilder` paired with `ext/pave/attrs`. Z3 enforces `h.in_open_tag == 1` across Plates so it is **statically impossible** to emit an attribute after closing a tag:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use std/html/builder as hb)
(use ext/pave/attrs as pa)

(let h (call hb::html_new 256))
(do (call hb::html_open h "form"))
(do (call pa::pave_post h "/notes"))
(do (call pa::pave_target h "#notes-list"))
(do (call pa::pave_swap h "morph:innerHTML"))
(do (call pa::pave_indicator h "#spinner"))
(do (call pa::pave_disabled_elt h "this"))
(do (call pa::pave_transition h))
(do (call hb::html_open h "button"))
(do (call hb::html_text h "Save"))
(do (call hb::html_close h "button"))
(do (call hb::html_close h "form"))
(let html (call hb::html_finish h))
```

</details>

---

## 6. XML, RSS, Atom & JSON Views

Non-HTML extensions in `views/` automatically switch to format-appropriate escaping and well-formedness checking:
- **`views/feed.xml` / `views/feed.rss` / `views/feed.atom`:** Strict XML tag-matching and XML entity escaping (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`). Serve with `ext/pave/page::rss_ok` or `xml_ok` (or `app::res_bytes_slice` with `application/rss+xml; charset=utf-8`).
- **`views/report.json`:** JSON string escaping for interpolated `{{ var }}` slots.
- **`views/robots.txt` / `views/email.md`:** Plain-text/Markdown rendering with zero HTML entity mangling.

---

**Previous:** [[Routing, Controllers & Negotiation|Pave-Routing-and-Requests]] · **Next:** [[Static Assets & Streaming|Pave-Assets-and-Static-Files]]
