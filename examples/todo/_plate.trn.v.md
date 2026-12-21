# todo

Self-contained dual-mode Terrane application sharing a single Z3-verified domain model and
crash-safe durable file store (`std/db/file_store`) across three interfaces from one compiled
native binary: a TTY-styled CLI (`std/cli/args` + `std/io/term`), a **Pave** web app
(`ext/pave` + compile-time verified `views/*.html` templates + `## Assets` static bundle + HTMX +
Pico CSS), and a JSON REST API (`std/json/builder`).

## Permissions
- Only: `alloc, io, fs, clock, net`

## Assets
- `/static/` <- `assets/`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, clock, fs, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked
