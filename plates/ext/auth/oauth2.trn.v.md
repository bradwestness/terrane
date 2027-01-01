# ext/auth/oauth2

OAuth 2.0 & OpenID Connect (OIDC) client helpers built on `std/crypto`, `std/text`, `std/json`,
`ext/http/client`, and `ext/auth/jwt`:
- RFC 7636 PKCE S256 (`pkce_challenge_s256`, `pkce_generate`)
- CSRF `state` / OIDC `nonce` generation & constant-time validation
- URL-encoded authorization URL & token-endpoint form body builders
- Authorization-code token exchange (`oauth2_exchange_code`) and JWKS retrieval (`oidc_fetch_jwks`)
- OIDC ID-token verification (`oidc_verify_id_token`) checking JWKS signature, `iss`, `aud`,
  `exp`, `nbf`, and constant-time `nonce` binding

## Permissions
- Only: `alloc, clock, rng, fs, net`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `ext/http` (allow: `alloc, clock, rng, fs, net`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Pure `net` OAuth 2.0 PKCE (`S256`) + OIDC verifier (no `http` capability needed). Always prefer `jwks_cache_new` + `oidc_verify_id_token_cached` over fetching JWKS per request, and allocate `JwksCache` once outside `(arena_scope ...)`. For Pave apps, prefer `ext/pave/oidc`.

## Behavior

### `pkce_challenge_s256(verifier: bytes) -> bytes`

Computes the RFC 7636 S256 PKCE `code_challenge = BASE64URL-ENCODE(SHA256(verifier))`.

| verifier | returns |
| --- | --- |
| "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk" | "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM" |

### `pkce_generate() -> PkcePair`

Generates a 43-character CSPRNG PKCE `code_verifier` (32 random bytes, Base64URL) and its
matching `S256` `code_challenge`.

### `oauth2_generate_state() -> bytes`

Generates a 43-character URL-safe CSPRNG `state` / `nonce` token (32 random bytes).

### `oauth2_validate_state(expected_state: bytes, received_state: bytes) -> bool`

Validates an OAuth2 callback `state` parameter against `expected_state` in constant time,
rejecting empty values (`len < 8`).

### `oauth2_authorize_url(auth_endpoint: bytes, client_id: bytes, redirect_uri: bytes, scope: bytes, state: bytes, nonce: bytes, code_challenge: bytes) -> bytes`

Builds a URL-encoded OAuth2/OIDC authorization URL with `response_type=code`, `client_id`,
`redirect_uri`, `scope`, `state`, optional `nonce`, and optional `code_challenge` +
`code_challenge_method=S256`.

### `oauth2_token_form_body(client_id: bytes, client_secret: bytes, code: bytes, redirect_uri: bytes, code_verifier: bytes) -> bytes`

Builds an `application/x-www-form-urlencoded` body for the OAuth2 `authorization_code` grant.

### `oauth2_exchange_code(token_endpoint: bytes, client_id: bytes, client_secret: bytes, code: bytes, redirect_uri: bytes, code_verifier: bytes) -> OAuth2TokenResult`

Exchanges an authorization `code` at `token_endpoint` via `ext/http/client` and parses
`access_token`, `id_token`, `refresh_token`, `token_type`, and `expires_in` from the JSON response.

### `oidc_fetch_jwks(jwks_uri: bytes) -> bytes`

Fetches and RFC 8259-validates a remote JWKS JSON document from `jwks_uri`, returning empty bytes
on transport or JSON validation failure.

### `oidc_verify_id_token(id_token: bytes, jwks_json: bytes, expected_iss: bytes, expected_aud: bytes, expected_nonce: bytes, now_sec: int, leeway_sec: int) -> ext/auth/jwt::JwtResult`

Verifies an OIDC ID token against `jwks_json` (signature + mandatory non-empty `expected_iss`,
`expected_aud`, `exp`, and `sub`, optional `nbf`, matching `azp` whenever present, and constant-time
`nonce` matching whenever `expected_nonce` is non-empty).

### `jwks_cache_new(ttl_sec: int) -> JwksCache`

Allocates an `arena_scope`-safe fixed-capacity (128 KiB) JWKS cache with TTL clamped to
`60..=86400` seconds (defaulting to `3600` seconds when `ttl_sec <= 0`). Allocate once in outer
server scope and reuse across requests.

- Unchecked: `allocates pre-sized 128 KiB arena-safe JwksCache slab`

### `oidc_verify_id_token_cached(cache: JwksCache, jwks_uri: bytes, id_token: bytes, expected_iss: bytes, expected_aud: bytes, expected_nonce: bytes, now_sec: int, leeway_sec: int) -> ext/auth/jwt::JwtResult`

Verifies an OIDC ID token using `cache` with zero network calls while the cached JWKS is fresh
(`now_sec - fetched_at < ttl_sec`). Automatically fetches and refreshes `cache` from `jwks_uri` on
cache miss, TTL expiration, or unknown `kid` (`JWT_ERR_KEY`) subject to a 30-second minimum refresh
cooldown to prevent cache-busting DoS amplification.

- Unchecked: `performs TTL-cached JWKS verification with automatic key-rotation refresh`

### `oauth2_google_preset() -> OAuth2ProviderPreset`

Returns the canonical Google OIDC / OAuth 2.0 endpoint preset (`issuer`, `auth_endpoint`,
`token_endpoint`, `jwks_uri`, `userinfo_endpoint`, and `"openid email profile"` scope).

- Returns `len(result.auth_endpoint) > 0 and len(result.token_endpoint) > 0 and len(result.jwks_uri) > 0`

### `oauth2_github_preset() -> OAuth2ProviderPreset`

Returns the canonical GitHub OAuth 2.0 endpoint preset (`auth_endpoint`, `token_endpoint`,
`userinfo_endpoint`, and `"read:user user:email"` scope).

- Returns `len(result.auth_endpoint) > 0 and len(result.token_endpoint) > 0`

### `oauth2_microsoft_preset(tenant: bytes) -> OAuth2ProviderPreset`

Returns the Microsoft Entra ID (v2.0) OIDC / OAuth 2.0 endpoint preset scoped to `tenant`
(defaulting to `"common"` when `tenant` is empty).

- Returns `len(result.auth_endpoint) > 0 and len(result.token_endpoint) > 0 and len(result.jwks_uri) > 0`

### `oauth2_discord_preset() -> OAuth2ProviderPreset`

Returns the canonical Discord OAuth 2.0 endpoint preset (`auth_endpoint`, `token_endpoint`,
`userinfo_endpoint`, and `"identify email"` scope).

- Returns `len(result.auth_endpoint) > 0 and len(result.token_endpoint) > 0`
