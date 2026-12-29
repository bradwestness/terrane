# site_builder/main

Pure-Terrane static site builder CLI for `terrane.westness.cc`.
Compiles all `docs/*.md` guides into `<out>/docs/*.html` (+ `index.html` and `search-index.json`)
using `ext/slipform/{markdown,site_index}` and the compile-time verified `site_builder/views/docs_page`
template, highlights static code examples in `<out>/{index,pave,weir}.html` via
`ext/slipform/highlight::highlight_html_blocks`, updates `<out>/sitemap.xml`, and emits
`<out>/presets.json`.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/slipform` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `main(args: string) -> int`

Runs the static site build targeting relative output directory `args` (defaulting to
`"site-dist"` when empty). Returns `0` on success or non-zero on error.

- Returns `result == 0 or result == 1`
