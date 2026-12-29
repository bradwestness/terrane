# ext/slipform/markdown

Pure, Z3-verified CommonMark/GFM Markdown compiler (`md_render_doc`) with YAML/TOML frontmatter
extraction, deterministic anchor slugification, `[[Label|Page]]` wikilinks, GFM tables, fenced
syntax-highlighted code blocks via `ext/slipform/highlight`, safe URL validation via
`std/html/builder::html_safe_href`, and plain-text stripping for search indexing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/slipform/highlight` (allow: `alloc`)

## Limits
- Wasm size: <= 40 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `md_slugify(text: bytes) -> bytes`

Converts a heading string into a lowercase ASCII hyphenated anchor ID (stripping inline backticks
and HTML tags, collapsing non-alphanumerics to `-`, returning `"section"` when empty).

- Returns `len(result) >= 1`

| text | returns |
| --- | --- |
| "1. Install Terrane" | "1-install-terrane" |
| "Hello `std/core`!" | "hello-std-core" |
| "   " | "section" |

### `md_strip_inline(text: bytes) -> bytes`

Strips Markdown links, `[[Label|Page]]` wikilinks, emphasis markers, backticks, and HTML tags
into single-space normalized plain text suitable for excerpts and search indexing.

- Returns `len(result) >= 0`

| text | returns |
| --- | --- |
| "See **Terrane** and [[Guide|Getting-Started]]" | "See Terrane and Guide" |
| "Run `terrane verify` [now](https://example.com)" | "Run terrane verify now" |

### `md_frontmatter_get(md: bytes, key: bytes) -> bytes`

Extracts the trimmed value of `key` from an optional leading YAML (`---`) or TOML (`+++`)
frontmatter block in `md` (stripping surrounding matching quotes), or returns `""` if absent.

- Returns `len(result) >= 0`

| md | key | returns |
| --- | --- | --- |
| "---\ntitle: \"Hello SSG\"\nsection: Guides\n---\n# Body" | "title" | "Hello SSG" |
| "---\ntitle: \"Hello SSG\"\n---\n# Body" | "missing" | "" |
| "# No frontmatter" | "title" | "" |

### `md_strip_frontmatter(md: bytes) -> bytes`

Removes a leading YAML (`---`) or TOML (`+++`) frontmatter block from `md`, returning the
remaining Markdown body unchanged when no frontmatter is present.

- Returns `len(result) <= len(md)`

| md | returns |
| --- | --- |
| "---\ntitle: Hi\n---\n# Hello" | "# Hello" |
| "# Hello" | "# Hello" |

### `md_render_inline(text: bytes, known_pages_nl: bytes, repo_url: bytes) -> bytes`

Renders inline Markdown (code spans, `<br>` tags, `[[Label|Page]]`/`[[Page]]` wikilinks,
`[label](url)` links validated via `std/html/builder::html_safe_href`, `**bold**`, and `*italic*`)
into HTML-escaped markup, resolving page slugs present in newline-delimited `known_pages_nl` to
`<slug>.html` and `../` repo links against `repo_url`.

- Returns `len(result) >= 0`

| text | known_pages_nl | repo_url | returns |
| --- | --- | --- | --- |
| "Use `terrane` & **Z3**" | "" | "" | "Use <code>terrane</code> &amp; <strong>Z3</strong>" |
| "[[Start|Getting-Started]]" | "Home\nGetting-Started\n" | "" | "<a href=\"Getting-Started.html\">Start</a>" |
| "[bad](javascript:alert(1))" | "" | "" | "<a href=\"#\">bad</a>" |

### `md_render_doc(md: bytes, known_pages_nl: bytes, repo_url: bytes) -> bytes`

Compiles a complete Markdown document into a `\x1e`-delimited 4-field record:
`<title>\x1e<headings_tsv>\x1e<plain_text>\x1e<body_html>`, where `headings_tsv` contains
`<level>\t<id>\t<text>\n` lines for `h2`/`h3` headings, safe `<details>`/`<summary>`/`</details>`
disclosure blocks render with `.docs-details` (allowlisting only `<code>` and `<strong>` inside
`<summary>`), and fenced code blocks are syntax-highlighted with `ext/slipform/highlight::highlight_code`
(displaying `lisp`/`trn` fences as `terrane`).

- Returns `len(result) >= 0`

| md | known_pages_nl | repo_url | returns |
| --- | --- | --- | --- |
| "# Hi\n\nHello" | "" | "" | b"Hi\x1e\x1eHello\x1e<p>Hello</p>" |

### `md_record_field(rec: bytes, field_idx: int) -> bytes`

Extracts the `field_idx`-th `\x1e`-separated field (`0` = title, `1` = headings TSV,
`2` = plain text, `3` = body HTML) from a record produced by `md_render_doc`.

- Returns `len(result) >= 0`

| rec | field_idx | returns |
| --- | --- | --- |
| b"Title\x1e2\ta\tA\n\x1ePlain\x1e<p>Hi</p>" | 0 | "Title" |
| b"Title\x1e2\ta\tA\n\x1ePlain\x1e<p>Hi</p>" | 3 | "<p>Hi</p>" |
| b"Title\x1e2\ta\tA\n\x1ePlain\x1e<p>Hi</p>" | 9 | "" |
