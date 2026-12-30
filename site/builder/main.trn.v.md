# site_builder/main

Pure-Terrane static site builder CLI for `terrane.westness.cc`.
Renders `index.html`, `pave.html`, `weir.html`, `videos.html`, and `sitemap.xml` from compile-time
verified Tarmac `site_builder/views/*.trn.{html,xml}` templates (highlighting code blocks via
`ext/slipform/highlight::highlight_html_blocks`), compiles all `docs/*.md` guides into
`<out>/docs/*.html` (+ `index.html` and `search-index.json`) via `ext/slipform/{markdown,site_index}`
with build-time `ssg_check_links` internal link & `#anchor` verification, emits `<out>/presets.json`
and `<out>/terrane.boot.mjs`, and supports `--serve [port]` zero-Node live-reload preview via
`ext/slipform/serve::slipform_serve`.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/slipform` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 768 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `main(args: string) -> int`

Runs the static site build targeting relative output directory `args` (defaulting to
`"site-dist"` when empty). Pass `--serve` (or `--serve <port>`) to build into `"site-dist"` and
launch the live-reload preview server on `127.0.0.1:<port>` (default `8080`). Returns `0` on
success or `1` on error.

- Returns `result == 0 or result == 1`
