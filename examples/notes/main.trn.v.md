# notes/main

Standalone native **Pave + SQLite + Google OAuth 2.0 / OIDC** HTTP/1.1 web application
(`examples/notes`), serving compile-time verified Pave pages/partials (`notes/views/*`),
fingerprinted static CSS/Lucide assets (`notes/assets`), optional Google OAuth 2.0 / OIDC
authentication with encrypted AEAD sessions, automatic CSRF, strict CSP nonces, and flash cookies
(`notes/auth`), a JSON REST API (`/api/notes`), and file-backed SQLite 3.55.0 persistence
(`notes/store`).

## Permissions
- Only: `alloc, async, io, fs, clock, net, rng`

## Dependencies
- `std` (allow: `alloc, async, io, fs, clock, net, rng`)
- `ext/pave` (allow: `alloc, clock, rng, fs, net`)
- `ext/http` (allow: `alloc, async, io, clock, fs, net, rng`)
- `ext/auth` (allow: `alloc, clock, rng, fs, net`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/graphql` (allow: `alloc`)
- `ext/config` (allow: `alloc, fs, io`)
- `ext/host` (allow: `alloc`)

## Limits
- Wasm size: <= 896 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `handle_request(db: ext/sqlite/db::SqliteDb, method: bytes, target: bytes, headers: bytes, body: bytes, boot_token: bytes) -> bytes`

Routes one HTTP/1.1 request across `/static/*`, `/__dev/boot`, `/health`, `GET/POST /api/notes`,
`DELETE /api/notes/:id`, `GET/POST /graphql`, `GET /graphql/sdl`, `/`, `/notes`, `/notes/:id/pin`,
and `/notes/:id/delete`, returning a `std/http/server` response envelope.

- Unchecked: `example application I/O or stateful demo handler`

### `main(args: string) -> int`

Dual-mode CLI and HTTP/1.1 server entrypoint supporting `add <title> [--body <text>] [--tag <tag>]`,
`list [--json]`, `delete <id>`, `serve [--port <N>]`, `--db-dir <dir>` (default `data/notes`),
and `--selftest <dir>` for deterministic SQLite + Pave round-trip verification.

- Unchecked: `example application I/O or stateful demo handler`
