# site_client

Pure-Terrane, Z3-verified browser WebAssembly controller (`Only: alloc, dom`) powering client-side
interactivity across **`terrane.westness.cc`**: theme toggle (`#theme-toggle` with `matchMedia`
and `localStorage` persistence), Docs Portal mobile sidebar drawer, one-click code-block clipboard
copying, and instant client-side documentation search with keyboard navigation (`Cmd/Ctrl+K`,
`ArrowUp`/`ArrowDown`, `Enter`, `Escape`).

Compiled directly to `wasm/site_ui.wasm` by `scripts/build-site.sh` and loaded via
`ext/browser/bridge::boot_module_js()` (`terrane.boot.mjs`) with zero hand-written UI JavaScript.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Entrypoint
- `main::mount`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
