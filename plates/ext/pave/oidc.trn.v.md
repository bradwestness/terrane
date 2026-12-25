# ext/pave/oidc

Batteries-included OAuth 2.0 / OpenID Connect (Google, Microsoft Entra, Okta, Keycloak, or custom
OIDC) authentication controllers for Pave apps on `ext/http/app` (`Only: alloc, clock, fs, net,
rng`). Composes `ext/auth/oauth2` (PKCE `S256`, TTL-cached JWKS with automatic key-rotation
refresh, RS256/ES256/EdDSA ID-token & `nonce` verification), `ext/pave/guard` (encrypted
ChaCha20-Poly1305 sessions & CSRF), and `ext/pave/flash` (one-shot AEAD flash banners) using
zero-copy `ext/http/app::res_header` / `res_set_cookie` / `res_redirect_status`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/time` (allow: `clock`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)
- `ext/auth` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Guidance
- Turnkey Google / custom OIDC sign-in controller (`oidc_google`, `oidc_with_endpoints`, `oidc_start_login`, `oidc_handle_callback`, `oidc_logout`, `oidc_check_session`, `oidc_handle_me`).
- Allocate `ext/auth/oauth2::jwks_cache_new(3600)` ONCE at startup outside `(arena_scope ...)` and store it in your handler context struct so JWKS keys stay cached across requests and auto-refresh on key rotation.

## Behavior

### `oidc_google(client_id: bytes, client_secret: bytes, session_secret: bytes, public_url: bytes, host: bytes, port: int) -> OidcConfig`

Creates an `OidcConfig` preconfigured for Google's production OAuth 2.0 / OIDC endpoints
(`https://accounts.google.com/o/oauth2/v2/auth`, `https://oauth2.googleapis.com/token`,
`https://www.googleapis.com/oauth2/v3/certs`, issuer `https://accounts.google.com`, callback
`<public_url>/auth/google/callback`, session cookie `__pave_sid`). Enables OIDC iff both
`client_id` and `client_secret` are non-empty, generates a 32-byte CSPRNG session key when
`session_secret` is shorter than 16 bytes, and enables `; Secure` cookies automatically for
`https://` public URLs.

- Unchecked: `constructs Google OIDC config with CSPRNG fallback session key`

### `oidc_with_endpoints(cfg: OidcConfig, auth_url: bytes, token_url: bytes, jwks_url: bytes, issuer: bytes) -> OidcConfig`

Overrides the OIDC authorization, token, JWKS, and issuer endpoints on `cfg` (keeping existing
values for empty arguments).

- Unchecked: `returns updated OidcConfig with custom OIDC provider endpoints`

### `oidc_with_cookies(cfg: OidcConfig, sid_cookie: bytes, oauth_cookie: bytes, callback_path: bytes) -> OidcConfig`

Customizes the session cookie name, temporary OAuth state cookie name, and callback path on `cfg`
(recomputing `redirect_uri` when `callback_path` is non-empty).

- Unchecked: `returns updated OidcConfig with custom cookie names and callback path`

### `oidc_start_login(cfg: OidcConfig, res: ext/http/app::Response) -> unit`

Initiates Authorization Code + RFC 7636 PKCE `S256` login: generates CSPRNG `state`, OIDC `nonce`,
and PKCE pair, seals them into an `HttpOnly; SameSite=Lax` AEAD cookie (10-minute TTL), and emits
a `302 Found` redirect to the OIDC provider's authorization URL.

- Unchecked: `seals PKCE/state/nonce cookie and emits 302 redirect to OIDC provider`

### `oidc_handle_callback(cfg: OidcConfig, cache: ext/auth/oauth2::JwksCache, req: ext/http/app::Request, res: ext/http/app::Response, ok_redirect: bytes, err_redirect: bytes) -> bool`

Completes the OIDC callback: validates `state` in constant time against the encrypted OAuth cookie,
exchanges the authorization code with `code_verifier`, verifies the signed ID token via
`oidc_verify_id_token_cached` (TTL-cached JWKS with automatic `kid`-rotation refresh + `iss`,
`aud`, `exp`, `nbf`, `nonce`), seals `{"sub","email","name"}` into the session cookie, clears the
temporary OAuth cookie, attaches a one-shot flash banner, and redirects to `ok_redirect` (or
flashes an error and redirects to `err_redirect` on failure). Returns `true` on success.

- Unchecked: `verifies OIDC callback, caches JWKS, sets session + flash cookies, and redirects`

### `oidc_logout(cfg: OidcConfig, req: ext/http/app::Request, res: ext/http/app::Response, redirect_to: bytes) -> unit`

Enforces CSRF protection when an authenticated session is present, clears the session cookie
(`Max-Age=0`), attaches a `"Signed out."` flash cookie, and redirects to `redirect_to`.

- Unchecked: `CSRF-protected logout clearing session cookie and flashing sign-out notice`

### `oidc_check_session(cfg: OidcConfig, req: ext/http/app::Request, res: ext/http/app::Response, login_url: bytes) -> OidcUser`

Enforces `require_session` and `require_csrf` on protected routes when `cfg.enabled` is `true`,
returning `OidcUser { ok, signed_in, payload, label }` (`ok == true, signed_in == false` when
`cfg.enabled == false`).

- Unchecked: `enforces encrypted session and CSRF guards returning OidcUser`

### `oidc_handle_me(cfg: OidcConfig, req: ext/http/app::Request, res: ext/http/app::Response, login_url: bytes) -> unit`

Serves `GET /auth/me`: returns `{"auth":false}` when OIDC is disabled, or enforces
`require_session` and emits the verified session claims JSON (`200 OK`) when authenticated.

- Unchecked: `serves verified OIDC user claims JSON or 401/redirect`
