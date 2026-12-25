# notes/auth

Thin Google OAuth 2.0 / OIDC route adapter for `examples/notes` powered by `ext/pave/oidc`,
`ext/auth/oauth2::JwksCache`, `ext/pave/flash`, and `ext/pave/guard`.

## Permissions
- Only: `alloc, clock, rng, fs, net`

## Dependencies
- `std` (allow: `alloc, clock, rng`)
- `ext/http` (allow: `alloc, clock, rng, fs, net`)
- `ext/auth` (allow: `alloc, clock, rng, fs, net`)
- `ext/pave` (allow: `alloc, clock, rng, fs, net`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Behavior

### `auth_cfg_new(client_id: bytes, client_secret: bytes, session_secret: bytes, public_url: bytes, host: bytes, port: int) -> ext/pave/oidc::OidcConfig`

Builds a Google OIDC configuration for `examples/notes` using `__notes_sid` and `__notes_oauth`
cookies.

- Unchecked: `delegates Google OIDC configuration to ext/pave/oidc`

### `auth_cfg_with_oidc(cfg: ext/pave/oidc::OidcConfig, auth_url: bytes, token_url: bytes, jwks_url: bytes, issuer: bytes) -> ext/pave/oidc::OidcConfig`

Overrides OIDC endpoints on `cfg` (preserving Google defaults for empty fields).

- Unchecked: `delegates endpoint overrides to ext/pave/oidc`

### `auth_handle_routes(cfg: ext/pave/oidc::OidcConfig, jwks_cache: ext/auth/oauth2::JwksCache, req: ext/http/app::Request, res: ext/http/app::Response) -> bool`

Handles `GET /login`, `GET /auth/google`, `GET /auth/google/callback`, `POST /auth/logout`, and
`GET /auth/me` on `res` using TTL-cached JWKS and zero-copy `ext/http/app` headers.

- Unchecked: `handles OAuth 2.0 / OIDC login, callback, logout, and /auth/me endpoints`

### `auth_check_web(cfg: ext/pave/oidc::OidcConfig, req: ext/http/app::Request, res: ext/http/app::Response) -> ext/pave/oidc::OidcUser`

Enforces encrypted session and CSRF route guards on protected web routes when `cfg.enabled` is
`true`.

- Unchecked: `delegates session and CSRF enforcement to ext/pave/oidc::oidc_check_session`
