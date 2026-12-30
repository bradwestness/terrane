# `examples/notes` — Full-Stack Local-First Web + CLI App (Pave + SQLite)

Flagship full-stack Terrane application combining **Pave** (compile-time verified HTML5 templates,
fingerprinted CSS & Lucide SVG assets, native Terrane Wasm HATEOAS partial swaps), embedded file-backed **SQLite 3.55.0**
(`ext/sqlite/db`), declarative **compile-time app wiring** (`## Config`, `## Services`, `## Routes`,
`/healthz`/`/readyz`), a JSON REST API, and a dual-mode CLI—all compiled into a single
zero-dependency native executable.

## What It Demonstrates

- **Zero-Runtime-Dependency SQLite 3.55.0 (`ext/sqlite/db`):** File-backed `notes.db` running inside
  a capability-sandboxed WASI preopen directory (`--db-dir`), using parameterized SQL bindings
  (`?1`, `?2`, `?3`) to prevent SQL injection by construction.
- **Pave Hypermedia UI (`ext/pave` + `views/*.html` + `## Assets`):** Zero inline HTML/CSS/SVG
  strings in code; templates are checked and compiled at build time with automatic XSS escaping,
  Pave live `#notes-list` swaps (`pave-get`/`pave-post`) on create/search/pin/delete, and content-fingerprinted
  `/static/app.<hash>.css` served with `ETag` / `304 Not Modified` / `immutable` cache headers.
- **Declarative App Wiring (`_plate.trn.v.md` -> synthesized `notes/app`):** Layered 12-factor
  config (`CLI flags > env vars > defaults`), ordered service startup/shutdown (`open_notes_db` ->
  `close`), and built-in Kubernetes-style `/healthz` and `/readyz` probes.
- **Dual-Mode CLI + Web + JSON API:** Use the exact same binary from your terminal (`notes add`,
  `notes list`, `notes delete`) or as an HTTP/1.1 web & REST server sharing the same SQLite file.
- **Optional Google OAuth 2.0 / OIDC Authentication (`notes/auth` + `ext/auth/oauth2` + `ext/pave/{guard,flash}`):**
  Set `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` to enable real Google Sign-In (Authorization
  Code + RFC 7636 PKCE `S256` + live RS256 JWKS ID-token verification over pure-Terrane TLS 1.3),
  encrypted ChaCha20-Poly1305 AEAD session cookies (`__notes_sid`), automatic `<meta name="csrf-token">`
  CSRF protection, strict per-request CSP nonces, and one-shot AEAD flash banners (`__pave_flash`).
- **Strict Least Privilege (`Only: alloc, async, io, fs, clock, net, rng`, NO `http`):** All
  outbound OAuth2/OIDC HTTPS calls run over pure-Terrane TLS 1.3 (`ext/tls/conn` + OS root CAs);
  `notes/store` is further attenuated to `Only: alloc, io, fs`.

## Project Layout

```text
examples/notes/
├── _plate.trn.v.md   # Permissions, ## Config, ## Services, ## Routes, ## Assets
├── store.trn.v.md    # SQLite 3.55.0 persistence & Pave list renderer (`Only: alloc, io, fs`)
├── main.trn.v.md     # Dual-mode CLI + HTTP/1.1 router + --selftest entrypoint
├── views/            # Compile-time verified typed Tarmac templates (layout, login, notes_list)
├── assets/           # app.css + inline Lucide SVG icons (notebook, plus, search, pin, trash)
└── .trn/             # Agent-authored hidden Terrane implementations
```

## Configuration

| Key | CLI Flag | Env Var | Default | Constraints |
| --- | --- | --- | --- | --- |
| `host` | `--host` | `NOTES_HOST` | `127.0.0.1` | non-empty |
| `port` | `--port` | `NOTES_PORT` | `8080` | `0..=65535` |
| `db_dir` | `--db-dir` | `NOTES_DB_DIR` | `data/notes` | non-empty |
| `selftest_dir` | `--selftest` | `NOTES_SELFTEST` | `""` | optional |
| `google_client_id` | `--google-client-id` | `GOOGLE_CLIENT_ID` | `""` | enables OAuth when set with secret |
| `google_client_secret` | `--google-client-secret` | `GOOGLE_CLIENT_SECRET` | `""` | enables OAuth when set with client id |
| `session_secret` | `--session-secret` | `NOTES_SESSION_SECRET` | `""` | `>= 16` bytes (random CSPRNG key if unset) |
| `public_url` | `--public-url` | `NOTES_PUBLIC_URL` | `""` | defaults to `http://<host>:<port>` |
| `oidc_auth_url` | `--oidc-auth-url` | `NOTES_OIDC_AUTH_URL` | Google OAuth2 URL | override for custom OIDC IdP |
| `oidc_token_url` | `--oidc-token-url` | `NOTES_OIDC_TOKEN_URL` | Google token URL | override for custom OIDC IdP |
| `oidc_jwks_url` | `--oidc-jwks-url` | `NOTES_OIDC_JWKS_URL` | Google JWKS URL | override for custom OIDC IdP |
| `oidc_issuer` | `--oidc-issuer` | `NOTES_OIDC_ISSUER` | `https://accounts.google.com` | override for custom OIDC IdP |

## HTTP Endpoints

| Method | Path | Description |
| --- | --- | --- |
| `GET` | `/login` | Branded "Continue with Google" sign-in page (when OAuth is enabled) |
| `GET` | `/auth/google` | Starts OAuth 2.0 Authorization Code + PKCE S256 flow (sets encrypted `__notes_oauth` cookie) |
| `GET` | `/auth/google/callback` | Validates state, exchanges PKCE code, verifies RS256 JWKS ID token & nonce, sets `__notes_sid` + flash |
| `POST` | `/auth/logout` | CSRF-protected logout clearing `__notes_sid` and flashing `"Signed out."` |
| `GET` | `/auth/me` | Returns verified OIDC claims (`sub`, `email`, `name`) as JSON (or `401` RFC 9457 JSON) |
| `GET` | `/` or `/notes?q=...` | Full Pave HTML page (or `#notes-list` partial when `Pave-Request: true`) |
| `POST` | `/notes` | Create a note from form fields (`title`, `body`, `tag`) and return updated HTML |
| `POST` | `/notes/:id/pin` | Toggle pin state on note `:id` |
| `POST` | `/notes/:id/delete` | Delete note `:id` |
| `GET` | `/api/notes` | Return all notes ordered by `pinned DESC, id DESC` as JSON |
| `POST` | `/api/notes` | Create a note (`201 Created` JSON `{"id":N,"created":true}`) |
| `DELETE` | `/api/notes/:id` | Delete note `:id` (`200 OK` JSON `{"deleted":true}`) |
| `GET` | `/graphql/sdl` | Public top-level GraphQL SDL contract (`schema.graphql`) |
| `POST` | `/graphql` | Column-projected GraphQL API (`ext/graphql` + `ext/query` -> SQLite `query_json_tlv`, zero `SELECT *`) |
| `GET` | `/graphql` | Zero-CDN GraphQL Playground (disabled fail-closed `404` unless `NOTES_PLAYGROUND=1` / `--playground 1`) |
| `GET` | `/health`, `/healthz`, `/readyz` | Service & lifecycle readiness JSON probes |
| `GET` | `/static/*` | Content-fingerprinted static CSS & assets (`ETag` + `immutable`) |

## Verify, Build, and Run

```bash
# 1. Verify Z3 contracts, Pave HTML templates, assets, and synthesized app wiring
terrane verify examples/notes

# 2. Build a standalone single-file native executable (SQLite + CSS + SVGs baked in)
terrane build examples/notes --native -o notes

# 3. Manage notes directly from the CLI
mkdir -p ./notes_data
./notes add "Ship Terrane 1.0" --body "Pave + SQLite + CLI in one binary" --tag milestone --db-dir ./notes_data
./notes list --db-dir ./notes_data

# 4. Serve the live Pave web UI, JSON REST API & GraphQL API over the same SQLite database
./notes --port 8080 --db-dir ./notes_data
# Open http://127.0.0.1:8080
# curl http://127.0.0.1:8080/api/notes
# curl http://127.0.0.1:8080/graphql/sdl
# curl -X POST http://127.0.0.1:8080/graphql -H 'Content-Type: application/json' \
#   -d '{"query":"{ notes(where: \"tag == \x27milestone\x27\", limit: 10) { id title tag } }"}'
# Or enable the zero-CDN GraphQL Playground in dev (`NOTES_PLAYGROUND=1 ./notes --port 8080`)
# and exercise endpoints directly from `examples/notes/notes.http`!

# 4b. Enable Sign in with Google (OAuth 2.0 + OIDC + PKCE S256 + Sessions + CSRF + CSP nonces)
# In Google Cloud Console -> APIs & Services -> Credentials -> Create OAuth client ID (Web application):
# Add Authorized redirect URI: http://127.0.0.1:8080/auth/google/callback
GOOGLE_CLIENT_ID="your-id.apps.googleusercontent.com" \
GOOGLE_CLIENT_SECRET="GOCSPX-your-secret" \
./notes --port 8080 --db-dir ./notes_data
# Open http://127.0.0.1:8080 -> redirects to /login -> Continue with Google!

# 5. Live development with automatic rebuild + browser reload on save
terrane dev examples/notes -- --port 8080 --db-dir ./notes_data

# 6. Run the built-in deterministic SQLite + XSS + persistence self-test
./notes --selftest /tmp/notes_selftest

# 7. Cross-compile for Linux ARM64, macOS ARM64, or Windows x86-64
terrane build examples/notes --native --target linux-arm64 -o notes-linux-arm64
terrane build examples/notes --native --target macos-arm64 -o notes-macos-arm64
terrane build examples/notes --native --target windows-x86_64 -o notes.exe
```
