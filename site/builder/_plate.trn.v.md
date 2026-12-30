# site_builder

Pure-Terrane static site generator for **`terrane.westness.cc`**, dogfooding `ext/slipform`
(`markdown`, `highlight`, `site_index`, `serve`) alongside Terrane's compile-time verified Tarmac
`views/*.trn.{html,xml}` templates (`@extends`, `@slot`, `@yield`, `@include`, `@theme`, `@params`,
`@raw`, `{{ expr }}`) to render `index.html`, `pave.html`, `weir.html`, `videos.html`, all Docs
Portal guides (with build-time `ssg_check_links` internal link/anchor auditing and `--serve`
live-reload preview), `search-index.json`, `presets.json`, `terrane.boot.mjs`, and `sitemap.xml` —
zero Node.js and zero Python.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/slipform` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/browser` (allow: `alloc`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 768 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Overflow: checked
