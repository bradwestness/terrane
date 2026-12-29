# site_builder/main

Pure-Terrane static site builder CLI for `terrane.westness.cc`.
Renders `index.html`, `pave.html`, `weir.html`, `videos.html`, and `sitemap.xml` from compile-time
verified Tarmac `site_builder/views/*.trn.{html,xml}` templates (highlighting code blocks via
`ext/slipform/highlight::highlight_html_blocks`), compiles all `docs/*.md` guides into
`<out>/docs/*.html` (+ `index.html` and `search-index.json`) via `ext/slipform/{markdown,site_index}`,
and emits `<out>/presets.json` and `<out>/terrane.boot.mjs`.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/slipform` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `main(args: string) -> int`

Runs the static site build targeting relative output directory `args` (defaulting to
`"site-dist"` when empty). Returns `0` on success or non-zero on error.

- Returns `result == 0 or result == 1`
