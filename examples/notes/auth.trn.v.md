# notes/auth

Google OAuth 2.0 / OpenID Connect (Authorization Code + RFC 7636 PKCE S256 + JWKS RS256/ES256/EdDSA
ID-token verification), encrypted AEAD session cookies (`__notes_sid`), automatic CSRF protection,
strict CSP nonces, and one-shot AEAD flash cookies (`__pave_flash`) for `examples/notes`.

## Permissions
- Only: `alloc, clock, rng, fs, net`

## Dependencies
- `std` (allow: `alloc, clock, rng`)
- `ext/http` (allow: `alloc, clock, rng, fs, net`)
- `ext/auth` (allow: `alloc, clock, rng, fs, net`)
- `ext/pave` (allow: `alloc, rng, net`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Behavior

### `auth_cfg_new(client_id: bytes, client_secret: bytes, session_secret: bytes, public_url: bytes, host: bytes, port: int) -> AuthCfg`

Builds `AuthCfg` defaulting to Google's production OAuth 2.0 / OIDC endpoints
(`https://accounts.google.com/o/oauth2/v2/auth`, `https://oauth2.googleapis.com/token`,
`https://www.googleapis.com/oauth2/v3/certs`, issuer `https://accounts.google.com`). Enables OAuth
iff both `client_id` and `client_secret` are non-empty, draws an ephemeral 32-byte CSPRNG session
key when `session_secret` is shorter than 16 bytes, derives `<public_url>/auth/google/callback`
(defaulting `public_url` to `http://<host>:<port>`), and enables `; Secure` cookies automatically
when `public_url` starts with `https://`.

- Unchecked: `constructs Google OAuth 2.0 / OIDC configuration with CSPRNG fallback key`

### `auth_cfg_with_oidc(cfg: AuthCfg, auth_url: bytes, token_url: bytes, jwks_url: bytes, issuer: bytes) -> AuthCfg`

Overrides the OIDC authorization, token, JWKS, and issuer endpoints on `cfg` (preserving defaults
for any empty argument).

- Unchecked: `returns updated AuthCfg with custom OIDC endpoints`

### `auth_handle_routes(cfg: AuthCfg, req: ext/http/app::Request, res: ext/http/app::Response, norm_headers: bytes) -> bool`

Handles `GET /login`, `GET /auth/google`, `GET /auth/google/callback`, `POST /auth/logout`, and
`GET /auth/me` on `res`, returning `true` if matched.

- Unchecked: `handles OAuth 2.0 / OIDC login, callback, logout, and /auth/me endpoints`

### `auth_check_web(cfg: AuthCfg, req: ext/http/app::Request, res: ext/http/app::Response) -> AuthUser`

Checks authentication and CSRF on protected web routes when `cfg.enabled` is `true`: enforces
`ext/pave/guard::require_session` (redirecting browsers to `/login` or returning `401` JSON) and
enforces `ext/pave/guard::require_csrf` on mutating methods. Returns `AuthUser` with `ok == true`
when authorized (or when `cfg.enabled == false` in local single-user mode).

- Unchecked: `enforces encrypted session and CSRF route guards on ext/http/app`
