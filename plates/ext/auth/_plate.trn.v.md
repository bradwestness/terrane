# ext/auth

Production authentication, token verification, session security, and OAuth2/OIDC helpers built
strictly on `std/crypto`, `std/json`, `std/text`, `std/http`, and `ext/http`:
- `ext/auth/jwt` (`Only: alloc`) — RFC 7519/7515/7517 JWT/JWS signing (`HS256`, `EdDSA`) and
  verification (`HS256`, `EdDSA`, `ES256`, `RS256`, and JWKS `kid` dispatch) with strict
  `alg: none` rejection and `exp`/`nbf`/`iss`/`aud` claim enforcement
- `ext/auth/session` (`Only: alloc, rng`) — HKDF + ChaCha20-Poly1305 authenticated encrypted
  cookie sessions with key rotation, AAD cookie-name binding, `Set-Cookie` formatting, and
  `Cookie` header extraction
- `ext/auth/csrf` (`Only: alloc, rng`) — HMAC-SHA256 session-bound and double-submit CSRF tokens
  with constant-time verification and expiry checks
- `ext/auth/oauth2` (`Only: alloc, clock, rng, fs, http, net`) — RFC 7636 PKCE S256, state/nonce
  generation and validation, one-liner provider presets (Google, GitHub, Microsoft, Discord),
  authorization URL building, token endpoint exchange, JWKS fetching, and OIDC ID-token verification
- `ext/auth/password` (`Only: alloc, rng`) — OWASP-default CSPRNG-salted Argon2id & PBKDF2-HMAC-SHA256
  PHC password hashing, constant-time verification, and transparent rehash detection
- `ext/auth/totp` (`Only: alloc, rng`) — RFC 4648 Base32, RFC 6238 SHA-1/SHA-256 TOTP 2FA with
  constant-time skew windows & `otpauth://` QR URIs, and prefixed SHA-256 hashed API keys (`trn_live_...`)
- `ext/auth/entra` (`Only: alloc, io, clock, rng, fs, http, net`) — Pure-Terrane Microsoft Entra
  ID / Azure Workload Identity (AKS OIDC federated token exchange), Managed Identity (IMDS &
  App Service / Container Apps `IDENTITY_ENDPOINT`), and Service Principal credential chain with
  pre-wired Azure SQL, PostgreSQL, MySQL, Redis, Event Hubs, Storage, and Cosmos DB scopes

## Permissions
- Only: `alloc, io, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `io`)
- `std/time` (allow: `clock`)
- `std/fs` (allow: `alloc, fs`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc, clock, fs, http, net`)
- `std/crypto` (allow: `alloc, clock, rng`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
