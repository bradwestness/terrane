# ext/pave/guard

Zero-boilerplate Pave authentication, session, CSRF, CEL policy route guards, and CSPRNG-salted
password KDF helpers (`Only: alloc, rng, net`) composing `ext/auth/{session,csrf}`,
`ext/cel/http`, `std/crypto/{kdf,rand}`, and `ext/pave/{app,hyper,router}` onto `ext/http/app`.

## Permissions
- Only: `alloc, rng, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `std/crypto` (allow: `alloc, rng`)
- `ext/http` (allow: `alloc, net`)
- `ext/auth` (allow: `alloc, rng`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Guidance
- Default auth/security guard for `ext/http/app`: `req_session_rotated`, `csrf_meta_tag` + `require_csrf` (auto-sent by `ext/pave/client`), `csp_nonce` + `csp_header_with_nonce`, `require_session`, `require_cel_policy`, `sign_purpose_token` / `verify_purpose_token`, `sign_url` / `verify_signed_url`, `req_client_ip` / `req_is_https`, `rate_limiter_new` / `require_rate_limit`, and `hash_password_argon2id` / `verify_password`.

## Behavior

### `req_session(req: ext/http/app::Request, key: bytes, cookie_name: bytes, now_sec: int) -> ext/auth/session::SessionResult`

Extracts `cookie_name` from `req`'s `Cookie` header and authenticates/decrypts it under `key` via
`ext/auth/session::session_open`.

- Unchecked: `inspects Cookie header slice on ext/http/app::Request`

### `req_session_rotated(req: ext/http/app::Request, primary_key: bytes, fallback_key: bytes, cookie_name: bytes, now_sec: int) -> ext/auth/session::SessionResult`

Authenticates `cookie_name` on `req` trying `primary_key` then `fallback_key` for zero-downtime key
rotation.

- Unchecked: `inspects Cookie header slice on ext/http/app::Request`

### `session_cookie_header(key: bytes, cookie_name: bytes, payload: bytes, now_sec: int, ttl_sec: int, secure: bool) -> bytes`

Seals `payload` with a fresh CSPRNG nonce and formats a hardened `Set-Cookie` header value
(`HttpOnly; SameSite=Lax; Path=/`).

- Given `len(key) >= 16 and ttl_sec > 0 and len(payload) <= 3072`
- Unchecked: `CSPRNG AEAD session sealing delegated to ext/auth/session`

### `session_clear_header(cookie_name: bytes, secure: bool) -> bytes`

Formats a `Set-Cookie` header value that clears `cookie_name` (`Max-Age=0`).

- Unchecked: `formats Set-Cookie clear header via ext/auth/session`

### `csrf_mint_for_session(secret: bytes, session_id: bytes, now_sec: int) -> bytes`

Mints a fresh session-bound HMAC-SHA256 CSRF token via `ext/auth/csrf::csrf_mint`.

- Given `len(secret) >= 16`
- Unchecked: `CSPRNG HMAC-SHA256 CSRF minting delegated to ext/auth/csrf`

### `csrf_meta_tag(token: bytes) -> bytes`

Emits an HTML-escaped `<meta name="csrf-token" content="...">` tag automatically read and injected
as `X-CSRF-Token` by `ext/pave/client` on mutating requests.

- Returns `len(result) >= 34`

### `csrf_hidden_input(token: bytes) -> bytes`

Emits an HTML-escaped `<input type="hidden" name="_csrf" value="...">` element for non-JS forms.

- Returns `len(result) >= 42`

### `req_csrf_token(req: ext/http/app::Request) -> bytes`

Extracts a submitted CSRF token from `X-CSRF-Token` header first, falling back to the `_csrf`
URL-encoded form field on `req`.

- Unchecked: `inspects X-CSRF-Token header and form body on ext/http/app::Request`

### `require_csrf(res: ext/http/app::Response, req: ext/http/app::Request, secret: bytes, session_id: bytes, now_sec: int, max_age_sec: int) -> bool`

Route guard enforcing CSRF protection: safe methods (`GET`, `HEAD`, `OPTIONS`) pass immediately
(`true`); mutating methods verify `req_csrf_token(req)` in constant time against `(secret,
session_id)` and short-circuit with `403 Forbidden` (RFC 9457 JSON or HTML according to `Accept`)
and return `false` on failure.

- Unchecked: `verifies CSRF token and emits 403 on ext/http/app::Response`

### `require_session(res: ext/http/app::Response, req: ext/http/app::Request, key: bytes, cookie_name: bytes, now_sec: int, login_url: bytes) -> ext/auth/session::SessionResult`

Route guard enforcing an authenticated session cookie: returns `SessionResult` with `ok == true`
when valid; otherwise automatically responds with `401 Unauthorized` (RFC 9457 `problem+json` when
`Accept` prefers JSON) or smart redirect (`Pave-Redirect` / `303 See Other`) to `login_url` and
returns `ok == false`.

- Unchecked: `authenticates session and emits 401 or redirect on ext/http/app::Response`

### `require_cel_policy(res: ext/http/app::Response, req: ext/http/app::Request, policy_cel: bytes, auth_sub: bytes, auth_role: bytes) -> bool`

Route guard evaluating declarative CEL authorization policy `policy_cel` via
`ext/cel/http::eval_http_policy` against `req` (`method`, `path`, lowercased `headers`,
`auth.{sub,role}`). Fails closed with `403 Forbidden` (RFC 9457 JSON or HTML) and returns `false`
on denial or policy error.

- Unchecked: `evaluates CEL HTTP policy and emits 403 on ext/http/app::Response`

### `hash_password_pbkdf2(password: bytes, iterations: int) -> bytes`

Draws a fresh 16-byte OS CSPRNG salt and computes a PHC `$pbkdf2-sha256$...` password hash via
`std/crypto/kdf::password_hash_pbkdf2`.

- Given `1 <= iterations <= 10000000`
- Unchecked: `CSPRNG-salted PBKDF2-HMAC-SHA256 delegated to std/crypto/kdf`

### `hash_password_argon2id(password: bytes, t_cost: int, m_cost_kib: int, lanes: int) -> bytes`

Draws a fresh 16-byte OS CSPRNG salt and computes a PHC `$argon2id$v=19$...` password hash via
`std/crypto/kdf::password_hash_argon2id`.

- Given `1 <= t_cost <= 64 and 1 <= lanes <= 8 and 8 * lanes <= m_cost_kib <= 65536`
- Unchecked: `CSPRNG-salted Argon2id delegated to std/crypto/kdf`

### `verify_password(password: bytes, phc_hash: bytes) -> bool`

Constant-time PHC password verifier supporting both `$argon2id$v=19$...` and `$pbkdf2-sha256$...`
via `std/crypto/kdf::password_verify`.

- Unchecked: `delegates constant-time PHC password verification to std/crypto/kdf`

### `csp_nonce() -> bytes`

Generates a fresh 128-bit (16-byte) Base64URL CSPRNG Content-Security-Policy nonce (`22` bytes).

- Returns `len(result) >= 16`

### `csp_header_with_nonce(nonce: bytes, extra_directives: bytes) -> bytes`

Formats a strict Content-Security-Policy header value binding `'nonce-<nonce>'` and
`'wasm-unsafe-eval'` (required for `ext/pave/client.wasm`), disallowing `<object>` and framing, and
sanitizing any CR/LF characters from `nonce` and `extra_directives`.

- Returns `len(result) >= 32`

### `sign_purpose_token(key: bytes, purpose: bytes, payload: bytes, now_sec: int, ttl_sec: int) -> bytes`

Signs `payload` bound to `purpose` (e.g. `"email-verify"`, `"password-reset"`, `"unsubscribe"`)
with expiration `now_sec + ttl_sec` using HMAC-SHA256 (`<b64url(payload)>.<exp>.<b64url(mac)>`).

- Given `len(key) >= 16 and len(purpose) >= 1 and ttl_sec > 0 and len(payload) <= 4096`
- Returns `len(result) >= 16`

### `verify_purpose_token(key: bytes, purpose: bytes, token: bytes, now_sec: int) -> bytes`

Verifies constant-time HMAC-SHA256 signature, purpose binding, and expiration (`now_sec <= exp`)
on `token`, returning the decoded payload on success or empty bytes on tampering, wrong purpose, or
expiration.

- Unchecked: `constant-time HMAC-SHA256 purpose-bound token verification`

### `sign_url(key: bytes, path_and_query: bytes, now_sec: int, ttl_sec: int) -> bytes`

Appends `&exp=<exp>&sig=<b64url_mac>` (or `?exp=...` when no query is present) to `path_and_query`
bound to HMAC-SHA256 over `"url-sig\0<path_and_query>\0<exp>"`.

- Given `len(key) >= 16 and 1 <= len(path_and_query) <= 65536 and ttl_sec > 0`
- Returns `len(result) > len(path_and_query)`

### `verify_signed_url(key: bytes, target: bytes, now_sec: int) -> bool`

Verifies the `exp` and constant-time HMAC-SHA256 `sig` query parameters on an incoming URL `target`
against `key` and `now_sec`.

- Unchecked: `constant-time HMAC-SHA256 signed URL verification`

### `req_client_ip(req: ext/http/app::Request, remote_ip: bytes, trust_proxy: bool) -> bytes`

Extracts the effective client IP address. When `trust_proxy == true`, returns the rightmost valid
hop appended by the trusted proxy in `X-Forwarded-For` (falling back to `X-Real-IP`, then
`remote_ip`); when `trust_proxy == false`, ignores proxy headers and returns `remote_ip`.

- Unchecked: `extracts trusted proxy client IP from Request headers`

### `req_client_ip_hops(req: ext/http/app::Request, remote_ip: bytes, trust_proxy: bool, trusted_hops: int) -> bytes`

Extracts the `trusted_hops`-th entry from the right of `X-Forwarded-For` (clamping `trusted_hops`
to `>= 1`) when `trust_proxy == true`, falling back to `X-Real-IP` then `remote_ip`.

- Unchecked: `extracts multi-hop trusted proxy client IP from Request headers`

### `req_is_https(req: ext/http/app::Request, trust_proxy: bool) -> bool`

Returns `true` when `trust_proxy == true` and the rightmost entry of `X-Forwarded-Proto` is `https`
(case-insensitive) or the rightmost `Forwarded` element explicitly sets `proto=https`.

- Unchecked: `inspects forwarded proto headers on Request`

### `rate_limiter_new(max_keys: int, burst: int, refill_per_sec: int) -> RateLimiter`

Allocates a bounded fixed-capacity per-key token-bucket `RateLimiter` (`1 <= max_keys <= 4096`,
`1 <= burst <= 100000`, `1 <= refill_per_sec <= 100000`) seeded with a per-instance CSPRNG key,
associative probing, and overflow protection so hash collisions cannot evict depleted buckets.

- Given `1 <= max_keys <= 4096 and 1 <= burst <= 100000 and 1 <= refill_per_sec <= 100000`
- Unchecked: `allocates bounded CSPRNG-keyed token-bucket RateLimiter state`

### `rate_limiter_allow(rl: RateLimiter, key: bytes, now_sec: int) -> int`

Refills `key`'s token bucket at `now_sec` and consumes 1 token if available, returning `0` when
allowed or a positive `retry_after_sec >= 1` when rate-limited.

- Returns `result >= 0`
- Unchecked: `stateful per-key token bucket refill and consumption`

### `require_rate_limit(res: ext/http/app::Response, req: ext/http/app::Request, rl: RateLimiter, key: bytes, now_sec: int) -> bool`

Route guard enforcing per-key rate limiting: returns `true` when allowed; otherwise sets
`Retry-After: <sec>` and emits `429 Too Many Requests` (RFC 9457 JSON or HTML according to
`Accept`) and returns `false`.

- Unchecked: `checks RateLimiter and writes 429 Too Many Requests on Response`
