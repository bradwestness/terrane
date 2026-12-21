# notes

Flagship **Pave + SQLite** web application demonstrating Terrane's full paved-path web stack:
compile-time verified `views/*.html` templates, `## Assets` content-fingerprinted CSS & Lucide
SVGs, `ext/pave/{page,hx,dev}` HTMX hypermedia helpers, and embedded file-backed SQLite 3.55.0
(`ext/sqlite/db`) compiled into a single self-contained native binary.

## Permissions
- Only: `alloc, io, fs, clock, net`

## Dependencies
- `std` (allow: `alloc, io, fs, clock, net`)
- `ext/pave` (allow: `alloc`)
- `ext/http` (allow: `alloc, io, clock, net`)
- `ext/sqlite` (allow: `alloc, io, fs`)

## Assets
- `/static/` <- `assets/`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked
