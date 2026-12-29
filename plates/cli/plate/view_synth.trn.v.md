# cli/plate/view_synth

Compile-time verified **Tarmac** multi-format template compiler for Plate `views/*` templates
(`.tmc.html`, `.tmc.xml`, `.tmc.rss`, `.tmc.atom`, `.tmc.svg`, `.tmc.txt`, `.tmc.md`, `.tmc.json`,
plus backward-compatible bare `.html`/`.xml`/`.rss`/`.atom`/`.svg`/`.txt`/`.md`/`.json`).
Parses typed `<!-- @params ... -->` or leading `@params ...` headers, expands compile-time
`@extends('layouts/base.html')` + `@slot('name')...@endslot` / `@yield('name'[, 'fallback'])`
layouts and `@include('partials/header.html')` partials (rejecting path traversal and cycles),
enforces format-appropriate compile-time structural validation (HTML5 balanced tags & void elements
for `.html`; strict case-sensitive balanced tags, `<?...?>`, and `<![CDATA[...]]>` for
`.xml`/`.rss`/`.atom`/`.svg`; disallowing `<script>` in `.svg`), validates `@if`/`@else`/`@endif`
and `@each (item in items) ... @endeach` branch/loop tag balance, declared variable references, and
compile-time `@asset(...)` / `@svg(...)` / `@wasm(...)` references against `_plate.trn.v.md`
`## Assets` and `client/<name>.trn.v.md`, and synthesizes a 100% dependency-free, Z3-verifiable
`<plate>/views/<name>` module exporting `render(...) -> bytes` and streaming `render_into(...)`
with format-aware auto-escaping (HTML, XML, JSON, or plain UTF-8) and safe URL scheme validation on
HTML/SVG URL attributes.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `view_format_from_path(path: bytes) -> int`

Maps a template file path's extension to its format mode (`0` = HTML, `1` = strict XML for
`.xml`/`.rss`/`.atom`, `2` = SVG, `3` = plain text for `.txt`/`.md`, `4` = JSON), or `-1` if
unsupported.

| path | returns |
| --- | --- |
| "views/page.tmc.html" | 0 |
| "views/page.html" | 0 |
| "views/feed.tmc.xml" | 1 |
| "views/feed.xml" | 1 |
| "views/feed.rss" | 1 |
| "views/feed.atom" | 1 |
| "views/badge.tmc.svg" | 2 |
| "views/badge.svg" | 2 |
| "views/email.txt" | 3 |
| "views/notes.md" | 3 |
| "views/payload.tmc.json" | 4 |
| "views/payload.json" | 4 |
| "views/style.css" | -1 |

### `view_ns_from_rel(cur_name: bytes, rel_path: bytes) -> bytes`

Converts a Plate namespace and a relative path under `views/` with a supported Tarmac (`.tmc.<ext>`)
or bare format extension into a valid Terrane module namespace (`<cur_name>/views/<stem>`), or empty
bytes if invalid.

| cur_name | rel_path | returns |
| --- | --- | --- |
| "weather" | "views/page.tmc.html" | "weather/views/page" |
| "weather" | "views/page.html" | "weather/views/page" |
| "weather" | "views/feed.tmc.xml" | "weather/views/feed" |
| "weather" | "views/feed.xml" | "weather/views/feed" |
| "weather" | "views/feed.rss" | "weather/views/feed" |
| "weather" | "views/partials/card.tmc.html" | "weather/views/partials/card" |
| "weather" | "views/partials/card.html" | "weather/views/partials/card" |
| "weather" | "views/email.txt" | "weather/views/email" |
| "weather" | "views/payload.tmc.json" | "weather/views/payload" |
| "weather" | "views/payload.json" | "weather/views/payload" |
| "weather" | "views/Bad.html" | "" |
| "weather" | "assets/app.css" | "" |
| "weather" | "views/.hidden.html" | "" |

### `synthesize_view_spec(ns: bytes, view_src: bytes) -> bytes`

Parses the optional `<!-- @params ... -->` or `@params ...` header (supporting `bytes`, `raw`,
`slice`, `bool`, and `int`/`i64`, where `slice` expands to zero-copy `(p: bytes, p_off: int, p_len: int)`)
from `view_src` and returns the canonical virtual `.trn.v.md` specification bytes for `<ns>` exporting
`render(...) -> bytes` and zero-copy streaming `render_into(_d: bytes, _c: buf, ...) -> bytes`, or empty
bytes if the `@params` header is malformed.

### `synthesize_view_module(ns: bytes, plate_dir: bytes, view_path: bytes, view_src: bytes) -> bytes`

Compiles `view_src` (using format mode inferred from `view_path`) into a dependency-free,
Z3-verifiable Terrane `.trn` module implementing `render(...) -> bytes` and streaming
`render_into(_d: bytes, _c: buf, ...) -> bytes`, resolving `@asset(...)`
and `@svg(...)` against `plate_dir/_plate.trn.v.md`. Returns `[0, module_bytes...]` on success or
`[1, utf8_error...]` on compile-time template error.

- Returns `len(result) >= 1`
