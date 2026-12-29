# site_builder

Pure-Terrane static site generator for **`terrane.westness.cc`**, dogfooding `ext/slipform`
(`markdown`, `highlight`, `site_index`) alongside Terrane's generalized compile-time verified
`views/*.html` templates (`@extends`, `@slot`, `@yield`, `@params`, `@raw`, `{{ expr }}`) to
compile all 45 Docs Portal guides, highlight static monograph code examples, emit `search-index.json`
and `presets.json`, and update `sitemap.xml` — zero Node.js and zero Python.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/slipform` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Overflow: checked
