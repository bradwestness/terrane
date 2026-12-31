# cli/plate/view_synth

Compile-time verified **Tarmac** multi-format template compiler for Plate `views/*` templates
(`.trn.html`, `.trn.xml`, `.trn.rss`, `.trn.atom`, `.trn.svg`, `.trn.txt`, `.trn.md`, `.trn.json`).
Parses typed `<!-- @params ... -->` or leading `@params ...` headers (supporting `bytes`/`string`,
`raw`, `slice`, `bool`, `int`/`i64`, declared `## Models` structs `ModelName`, typed model lists
`ModelName[]` (`ModelNameList`), and `FormErrors`), expands compile-time
`@extends('layouts/base.trn.html')` + `@slot('name')...@endslot` / `@yield('name'[, 'fallback'])`
layouts, parameterized `@include('partials/header.trn.html', k=v, ...)` partials, and
`@component('components/card.trn.html', k=v, ...) ... @endcomponent` slot components (rejecting
path traversal and cycles), enforces format-appropriate compile-time structural validation (HTML5
balanced tags & void elements for `.trn.html`; strict case-sensitive balanced tags, `<?...?>`, and
`<![CDATA[...]]>` for `.trn.xml`/`.trn.rss`/`.trn.atom`/`.trn.svg`; disallowing `<script>` in
`.trn.svg`), validates `@if`/`@elseif`/`@else`/`@endif` comparisons (`==`, `!=`, `<`, `<=`, `>`,
`>=`, `&&`, `||`, `!`, `len(...)`, `default(val, fallback)`), typed
`@each (item in items) ... [@empty ...] @endeach` loops over both `ModelName[]` lists and
newline-delimited `bytes` with scoped loop metadata (`loop.index`/`@loop.index`,
`loop.first`/`@loop.first`, `loop.last`/`@loop.last`), field access (`{{ form.title }}`), form/data
directives (`@error(errors, 'field')`, `@invalid(errors, 'field')`, `@checked(expr)`,
`@selected(expr)`, `@json(expr)`), compile-time `@theme(...)` zero-FOUC theme bootstrap tags in
`.trn.html`, and compile-time `@asset(...)` / `@svg(...)` / `@wasm(...)` references against
`_plate.trn.v.md` `## Assets` and `client/<name>.trn.v.md`, and synthesizes a Z3-verifiable
`Only: alloc` `<plate>/views/<name>` module exporting `render(...) -> bytes` and streaming
`render_into(...)` with format-aware auto-escaping (HTML, XML, JSON, or plain UTF-8) and safe URL
scheme validation on HTML/SVG URL attributes.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `view_format_from_path(path: bytes) -> int`

Maps a Tarmac template file path's compound `.trn.<ext>` extension to its format mode (`0` = HTML
for `.trn.html`, `1` = strict XML for `.trn.xml`/`.trn.rss`/`.trn.atom`, `2` = SVG for `.trn.svg`,
`3` = plain text for `.trn.txt`/`.trn.md`, `4` = JSON for `.trn.json`), or `-1` if unsupported
(including bare `.html`/`.xml`/etc.).

| path | returns |
| --- | --- |
| "views/page.trn.html" | 0 |
| "views/page.html" | -1 |
| "views/feed.trn.xml" | 1 |
| "views/feed.trn.rss" | 1 |
| "views/feed.trn.atom" | 1 |
| "views/feed.xml" | -1 |
| "views/badge.trn.svg" | 2 |
| "views/badge.svg" | -1 |
| "views/email.trn.txt" | 3 |
| "views/notes.trn.md" | 3 |
| "views/payload.trn.json" | 4 |
| "views/payload.json" | -1 |
| "views/style.css" | -1 |

### `view_ns_from_rel(cur_name: bytes, rel_path: bytes) -> bytes`

Converts a Plate namespace and a relative path under `views/` with a supported Tarmac `.trn.<ext>`
extension into a valid Terrane module namespace (`<cur_name>/views/<stem>`), or empty bytes if
invalid.

| cur_name | rel_path | returns |
| --- | --- | --- |
| "weather" | "views/page.trn.html" | "weather/views/page" |
| "weather" | "views/page.html" | "" |
| "weather" | "views/feed.trn.xml" | "weather/views/feed" |
| "weather" | "views/feed.trn.rss" | "weather/views/feed" |
| "weather" | "views/partials/card.trn.html" | "weather/views/partials/card" |
| "weather" | "views/email.trn.txt" | "weather/views/email" |
| "weather" | "views/payload.trn.json" | "weather/views/payload" |
| "weather" | "views/Bad.trn.html" | "" |
| "weather" | "assets/app.css" | "" |
| "weather" | "views/.hidden.trn.html" | "" |

### `synthesize_view_spec(ns: bytes, view_src: bytes) -> bytes`

Parses the optional `<!-- @params ... -->` or `@params ...` header (supporting `bytes`/`string`,
`raw`, `slice`, `bool`, `int`/`i64`, `FormErrors`, declared `## Models` structs `ModelName`, and
typed lists `ModelName[]`) from `view_src` and returns the canonical virtual `.trn.v.md`
specification bytes for `<ns>` exporting `render(...) -> bytes` and zero-copy streaming
`render_into(_d: bytes, _c: buf, ...) -> bytes`, or empty bytes if the `@params` header is
malformed.

### `synthesize_view_module(ns: bytes, plate_dir: bytes, view_path: bytes, view_src: bytes) -> bytes`

Compiles `view_src` (using format mode inferred from `view_path`) into a dependency-free,
Z3-verifiable Terrane `.trn` module implementing `render(...) -> bytes` and streaming
`render_into(_d: bytes, _c: buf, ...) -> bytes`, resolving `@asset(...)`
and `@svg(...)` against `plate_dir/_plate.trn.v.md`. Returns `[0, module_bytes...]` on success or
`[1, utf8_error...]` on compile-time template error.

- Returns `len(result) >= 1`
