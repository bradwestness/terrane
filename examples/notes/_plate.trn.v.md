# notes

Flagship **Pave + SQLite** web application demonstrating Terrane's full paved-path web stack:
compile-time verified `views/*.html` templates, `## Assets` content-fingerprinted CSS & Lucide
SVGs, `ext/pave/{page,hyper,dev}` native Terrane Wasm hypermedia helpers, and embedded file-backed SQLite 3.55.0
(`ext/sqlite/db`) compiled into a single self-contained native binary.

## Permissions
- Only: `alloc, async, io, fs, clock, net, rng`

## Dependencies
- `std` (allow: `alloc, async, io, fs, clock, net, rng`)
- `ext/pave` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, io, clock, fs, net, rng`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/config` (allow: `alloc, fs, io`)
- `ext/host` (allow: `alloc`)

## Config
| Key | Type | Default | Env | Flag | Constraints |
| --- | --- | --- | --- | --- | --- |
| `host` | `bytes` | `"127.0.0.1"` | `NOTES_HOST` | `--host` | non-empty |
| `port` | `int` | `8080` | `NOTES_PORT` | `--port` | `0..=65535` |
| `db_dir` | `bytes` | `".terrane/notes_data"` | `NOTES_DB_DIR` | `--db-dir` | non-empty |
| `selftest_dir` | `bytes` | `""` | `NOTES_SELFTEST` | `--selftest` | |

## Services
- `db`: `ext/sqlite/db::SqliteDb` (init: `notes/store::open_notes_db(cfg.db_dir)`, ready: `ext/sqlite/db::is_open`, stop: `ext/sqlite/db::close`)

## Routes
- `GET /health` -> `handle_request`
- `GET /api/notes` -> `handle_request`
- `POST /api/notes` -> `handle_request`
- `DELETE /api/notes/:id` -> `handle_request`
- `GET /` -> `handle_request`
- `GET /notes` -> `handle_request`
- `POST /notes` -> `handle_request`
- `POST /notes/:id/pin` -> `handle_request`
- `POST /notes/:id/delete` -> `handle_request`

## Assets
- `/static/` <- `assets/`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked
