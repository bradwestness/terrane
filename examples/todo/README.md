# todo — Dual-Mode Verified Terrane App (CLI + HTMX Web UI + JSON API)

A self-contained, Z3-verified Terrane application that compiles to a **zero-dependency,
single-file native executable** exposing the exact same verified domain logic and crash-safe
durable file store (`std/db/file_store`) simultaneously as:

1. **TTY-styled CLI** (`add`, `list`, `toggle`, `delete`, `stats`) via `std/cli/args` + `std/io/term`
2. **Live Pave Web App** (`/`, `/static/*`, `/ui/todos`, `/ui/todos/:id/toggle`, `/ui/todos/:id`) built with `ext/pave/page`, compile-time verified `views/*.html` templates, BLAKE3-fingerprinted `## Assets` (`assets/app.css` + 5 Lucide SVG icons), HTMX, and Pico CSS
3. **JSON REST API** (`/health`, `/api/stats`, `/api/todos`, `/api/todos/:id/toggle`, `/api/todos/:id`) served over native HTTP/1.1 keep-alive connections via `std/http/serve` inside per-connection `(arena_scope ...)`

## Project Layout

```text
examples/todo/
├── _plate.trn.v.md          # Capability ceiling, ## Assets (/static/ <- assets/), & limits
├── domain.trn.v.md          # Z3-verified domain model & atomic std/db/file_store CRUD
├── web.trn.v.md             # Pave web UI (ext/pave/page + views/ + assets/) & JSON REST API router
├── main.trn.v.md            # Dual-mode CLI + constant-memory HTTP/1.1 server entrypoint
├── assets/                  # Static CSS & Lucide SVG icons (compiled into todo/assets)
├── views/                   # Compile-time verified HTML5 templates (compiled into todo/views/*)
├── tests/todo_suite.trn.v.md # Native unit test suite
└── .trn/                    # Agent-authored Terrane IR implementations
```

## Verify, Test, and Build a Single-File Executable

From inside `examples/todo/` (or pass `examples/todo` from the repo root):

```bash
cd examples/todo

# 1. Verify all contracts with Z3 & run unit tests
terrane verify .
terrane test .

# 2. Build a standalone single-file native executable
terrane build . --native -o todo

# 3. Use it from the CLI (persisted atomically in todos.tkv)
./todo add "Ship Terrane HTTP/1.1 server"
./todo add "Try the live HTMX web UI"
./todo list
./todo toggle 1
./todo list --open

# 4. Serve the live HTMX + Pico CSS web UI and JSON API over the exact same file!
./todo serve --host 127.0.0.1 --port 8080 --db todos.tkv
# Open http://127.0.0.1:8080/ in a browser, or query the JSON API:
curl http://127.0.0.1:8080/api/todos
curl -X POST http://127.0.0.1:8080/api/todos -d '{"title":"Added via HTTP"}'
# Stop the server and run `./todo list` — your HTTP changes are already persisted!

# 5. Cross-compile single-file binaries for any supported platform
terrane build . --target linux-arm64 -o todo-linux-arm64
terrane build . --target macos-arm64 -o todo-macos-arm64
terrane build . --target windows-x86_64 -o todo.exe
```
