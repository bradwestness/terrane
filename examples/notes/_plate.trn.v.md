# notes

Flagship **Pave + SQLite + Google OAuth 2.0 / OIDC** web application demonstrating Terrane's full
paved-path web stack: compile-time verified `views/*.html` templates, `## Assets`
content-fingerprinted CSS & Lucide SVGs, `ext/pave/{app,router,hyper,guard,flash,dev}` native
Terrane Wasm hypermedia + session/CSRF/CSP/flash helpers, `ext/auth/oauth2` Google OAuth 2.0 / OIDC
(Authorization Code + PKCE S256 + JWKS RS256/ES256/EdDSA ID-token verification), and embedded
file-backed SQLite 3.55.0 (`ext/sqlite/db`) compiled into a single self-contained native binary.

## Permissions
- Only: `alloc, async, io, fs, clock, net, rng`

## Dependencies
- `std` (allow: `alloc, async, io, fs, clock, net, rng`)
- `ext/pave` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/http` (allow: `alloc, async, io, clock, fs, net, rng`)
- `ext/auth` (allow: `alloc, clock, rng, fs, net`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/graphql` (allow: `alloc`)
- `ext/config` (allow: `alloc, fs, io`)
- `ext/host` (allow: `alloc`)

## Config
| Key | Type | Default | Env | Flag | Constraints |
| --- | --- | --- | --- | --- | --- |
| `host` | `bytes` | `"127.0.0.1"` | `NOTES_HOST` | `--host` | non-empty |
| `port` | `int` | `8080` | `NOTES_PORT` | `--port` | `0..=65535` |
| `db_dir` | `bytes` | `"data/notes"` | `NOTES_DB_DIR` | `--db-dir` | non-empty |
| `selftest_dir` | `bytes` | `""` | `NOTES_SELFTEST` | `--selftest` | |
| `google_client_id` | `bytes` | `""` | `GOOGLE_CLIENT_ID` | `--google-client-id` | |
| `google_client_secret` | `bytes` | `""` | `GOOGLE_CLIENT_SECRET` | `--google-client-secret` | |
| `session_secret` | `bytes` | `""` | `NOTES_SESSION_SECRET` | `--session-secret` | |
| `public_url` | `bytes` | `""` | `NOTES_PUBLIC_URL` | `--public-url` | |
| `oidc_auth_url` | `bytes` | `"https://accounts.google.com/o/oauth2/v2/auth"` | `NOTES_OIDC_AUTH_URL` | `--oidc-auth-url` | non-empty |
| `oidc_token_url` | `bytes` | `"https://oauth2.googleapis.com/token"` | `NOTES_OIDC_TOKEN_URL` | `--oidc-token-url` | non-empty |
| `oidc_jwks_url` | `bytes` | `"https://www.googleapis.com/oauth2/v3/certs"` | `NOTES_OIDC_JWKS_URL` | `--oidc-jwks-url` | non-empty |
| `oidc_issuer` | `bytes` | `"https://accounts.google.com"` | `NOTES_OIDC_ISSUER` | `--oidc-issuer` | non-empty |
| `playground` | `int` | `0` | `NOTES_PLAYGROUND` | `--playground` | `0..=1` |

## Services
- `db`: `ext/sqlite/db::SqliteDb` (init: `notes/store::open_notes_db(cfg.db_dir)`, ready: `ext/sqlite/db::is_open`, stop: `ext/sqlite/migrate::checkpoint_and_close`)

## Routes
- `GET /health` -> `handle_request`
- `GET /login` -> `handle_request`
- `GET /auth/google` -> `handle_request`
- `GET /auth/google/callback` -> `handle_request`
- `POST /auth/logout` -> `handle_request`
- `GET /auth/me` -> `handle_request`
- `GET /api/notes` -> `handle_request`
- `POST /api/notes` -> `handle_request`
- `DELETE /api/notes/:id` -> `handle_request`
- `GET /graphql` -> `handle_request`
- `GET /graphql/sdl` -> `handle_request`
- `POST /graphql` -> `handle_request`
- `GET /` -> `handle_request`
- `GET /notes` -> `handle_request`
- `POST /notes` -> `handle_request`
- `POST /notes/:id/pin` -> `handle_request`
- `POST /notes/:id/delete` -> `handle_request`

## Assets
- `/static/` <- `assets/`

## Models

### `CreateNote`
- `title: string` (required, trim, len: 1..=120)
- `body: string` (trim, len: 0..=2000)
- `tag: string` (trim, len: 0..=32)

### `NoteItem`
- `id: int`
- `title: string`
- `body: string`
- `tag: string` (default: "general")
- `pinned: bool`
- `pin_url: string`
- `del_url: string`

## GraphQL
- Schema: `schema.graphql`
- Endpoint: `/graphql`
- Table: `notes`
- Dialect: `sqlite`
- Auth: `op == 'query' || auth.role == 'editor' || auth.role == 'admin'`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 896 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked
