# cli/plate/view_synth

Compile-time verified HTML template compiler for Plate `views/*.html` templates.
Parses typed `<!-- @params ... -->` headers, validates balanced HTML tags, `@if`/`@else`/`@endif`
branch balance, declared variable references, and compile-time `@asset(...)` / `@svg(...)`
references against `_plate.trn.v.md` `## Assets`, and synthesizes a 100% dependency-free,
Z3-verifiable `<plate>/views/<name>` module exporting `render(...) -> bytes` with context-aware
auto-escaping and safe URL scheme validation on `href`/`src`/`action`/`hx-*` attributes.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `view_ns_from_rel(cur_name: bytes, rel_html: bytes) -> bytes`

Converts a Plate namespace and a relative path under `views/` ending in `.html` into a valid
Terrane module namespace (`<cur_name>/views/<stem>`), or empty bytes if invalid.

| cur_name | rel_html | returns |
| --- | --- | --- |
| "weather" | "views/page.html" | "weather/views/page" |
| "weather" | "views/partials/card.html" | "weather/views/partials/card" |
| "weather" | "views/Bad.html" | "" |
| "weather" | "assets/app.css" | "" |
| "weather" | "views/.hidden.html" | "" |

### `synthesize_view_spec(ns: bytes, view_src: bytes) -> bytes`

Parses the optional `<!-- @params ... -->` header from `view_src` and returns the canonical
virtual `.trn.v.md` specification bytes for `<ns>` exporting `render(...) -> bytes`, or empty
bytes if the `@params` header is malformed.

### `synthesize_view_module(ns: bytes, plate_dir: bytes, view_src: bytes) -> bytes`

Compiles `view_src` into a dependency-free, Z3-verifiable Terrane `.trn` module implementing
`render(...) -> bytes`, resolving `@asset(...)` and `@svg(...)` against `plate_dir/_plate.trn.v.md`.
Returns `[0, module_bytes...]` on success or `[1, utf8_error...]` on compile-time template error
(unbalanced tags, unknown variable, missing asset, unsafe SVG, or malformed directive).

- Returns `len(result) >= 1`
