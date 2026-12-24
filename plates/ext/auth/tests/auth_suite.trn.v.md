# ext/auth/tests/auth_suite

Native test suite for `ext/auth/{jwt,session,csrf,oauth2}` covering:
- JWT `HS256` & `EdDSA` signing and verification
- OpenSSL-generated `ES256` (P-256) and `RS256` (RSA-2048) JWT verification via multi-key JWKS
- Strict rejection of `alg: "none"`, key-confusion `HS256` via JWKS, expired (`exp`), future
  (`nbf`), wrong issuer (`iss`), wrong audience (`aud` string & array), and tampered signatures
- Authenticated encrypted cookie sessions (`session_seal_with_nonce`, `session_open`,
  `session_open_rotated`, AAD cookie-name binding, expiry, `Set-Cookie`, and `Cookie` parsing)
- HMAC-SHA256 session-bound CSRF mint/verify/reject and double-submit verification
- OAuth2/OIDC PKCE S256 RFC 7636 vector, authorize URL encoding, token form body, callback
  state validation, and OIDC ID-token `nonce` verification

## Permissions
- Only: `alloc`

## Dependencies
- `std/crypto` (allow: `alloc`)
- `ext/auth` (allow: `alloc`)

## Limits
- Wasm size: <= 200 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_jwt_and_jwks_all_algs() -> bool`

Verifies `HS256`, `EdDSA`, OpenSSL `ES256`, and OpenSSL `RS256` JWTs against a multi-key JWKS,
plus `alg: none`, expiry, `nbf`, `iss`, `aud`, and tamper rejections.

### `test_session_cookies_and_rotation() -> bool`

Verifies encrypted cookie sealing, AAD cookie-name binding, zero-downtime key rotation, expiry
handling, sanitized `Set-Cookie` formatting, and `Cookie` request header extraction.

### `test_csrf_and_oauth2_oidc() -> bool`

Verifies session-bound CSRF tokens, double-submit verification, RFC 7636 PKCE S256, OAuth2
authorize URL + token form body encoding, state validation, and OIDC `nonce` enforcement.

### `test_entra_wli_and_managed_identity() -> bool`

Verifies Microsoft Entra ID Azure DB scope helpers, `.default` resource conversion, sovereign-cloud
token URL construction & tenant path-traversal rejection, RFC 7523 Workload Identity and
client-credentials form bodies, IMDS / App Service Managed Identity targets, Entra v2 + IMDS JSON
token response parsing, and token freshness / refresh-margin checks.
