# site_builder

Pure-Terrane static site generator for **`terrane.westness.cc`**, dogfooding `ext/slipform`
(`markdown`, `highlight`, `site_index`) alongside Terrane's compile-time verified Tarmac
`views/*.trn.{html,xml}` templates (`@extends`, `@slot`, `@yield`, `@include`, `@theme`, `@params`,
`@raw`, `{{ expr }}`) to render `index.html`, `pave.html`, `weir.html`, `videos.html`, all Docs
Portal guides, `search-index.json`, `presets.json`, `terrane.boot.mjs`, and `sitemap.xml` — zero
Node.js and zero Python.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/slipform` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Overflow: checked
