# Terrane Notes — Pave + SQLite Web App (`examples/notes`)

Flagship full-stack Terrane web application pairing **Pave** (`ext/pave/{page,hx,dev}`,
compile-time verified `views/*.html` templates, `## Assets` fingerprinted CSS & Lucide SVG icons)
with embedded, file-backed **SQLite 3.55.0** (`ext/sqlite/db`) compiled ahead-of-time into a
single self-contained native executable.

## Features

- **Real embedded SQLite 3.55.0 (`ext/sqlite/db`):** File-backed `notes.db` stored inside a
  sandboxed WASI preopen directory (`--db-dir`), using parameterized SQL bindings (`?1`, `?2`, `?3`)
  for create, search (`LIKE`), pin/unpin, delete, and direct JSON export (`/api/notes`).
- **Pave Hypermedia UI (`ext/pave` + `views/*.html` + `## Assets`):** Zero inline HTML/CSS/SVG
  strings; compile-time verified HTML5 templates auto-escape user input, swap `#notes-list` live
  with HTMX on create/search/pin/delete, and serve content-fingerprinted `/static/app.<hash>.css`
  with `ETag` / `304 Not Modified` / `immutable` caching.
- **Single-file native deployment:** Zero runtime `.wasm`, `.so`, `.dll`, or external DB server
  needed.

## Verify, Build, and Run

```bash
terrane verify examples/notes
terrane build examples/notes --native -o notes
./notes --port 8080 --db-dir ./notes_data
# Open http://127.0.0.1:8080 (or GET http://127.0.0.1:8080/api/notes)

# Or run live with hot reload:
terrane dev examples/notes -- --port 8080
```
