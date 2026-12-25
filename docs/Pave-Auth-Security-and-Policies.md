# Pave: Auth, Sessions, CSRF, CSP & Authorization Policies

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

**`ext/pave/guard`** (`Only: alloc, rng, net`) wires Terrane's verified cryptography (`std/crypto/kdf`), AEAD sessions (`ext/auth/session`), HMAC CSRF tokens (`ext/auth/csrf`), strict CSP nonces, and declarative Google CEL policies (`ext/cel/http`) directly onto `ext/http/app` with fail-closed one-liner route guards.

---

## 1. Password Hashing & Verification (Argon2id / PBKDF2)

Always hash passwords with a fresh 16-byte OS CSPRNG salt in standard PHC string format (`$argon2id$v=19$...` or `$pbkdf2-sha256$...`) and verify in constant time:

```lisp
(use ext/pave/guard as guard)

; Argon2id (recommended default: t_cost=3, m_cost_kib=65536 [64 MiB], lanes=1)
(let phc_hash (call guard::hash_password_argon2id password 3 65536 1))

; Or PBKDF2-HMAC-SHA256 (e.g. 600,000 iterations)
(let pbkdf2_hash (call guard::hash_password_pbkdf2 password 600000))

; Constant-time verification (auto-detects $argon2id$ vs $pbkdf2-sha256$)
(let ok (call guard::verify_password submitted_password stored_phc_hash))
```

---

## 2. Encrypted Stateless Sessions & Key Rotation

`ext/pave/guard` wraps `ext/auth/session` (HKDF-SHA256 + ChaCha20-Poly1305 AEAD, `HttpOnly; SameSite=Lax; Path=/`, optional `Secure`) directly on `ext/http/app::Request`:

```lisp
(use std/http/server as srv)
(use std/time/clock as clk)
(use ext/pave/guard as guard)

; 1. On successful POST /login — seal JSON/text payload (<= 3072 bytes) into Set-Cookie:
(let now (div (call clk::now_ms) 1000))
(let sc  (call guard::session_cookie_header session_key "__Host-sid" "user:42:admin" now 86400 true))
(let env (call srv::with_header (call page::redirect_smart hdrs "/dashboard") "Set-Cookie" sc))
(do (call app::res_send_envelope res env))

; 2. Read session on subsequent requests (or rotate seamlessly with primary + fallback key):
(let sess (call guard::req_session req session_key "__Host-sid" now))
(let sess_rot (call guard::req_session_rotated req new_key old_key "__Host-sid" now))
; When (get sess ok) is true, (get sess payload) holds "user:42:admin"

; 3. On POST /logout — expire cookie immediately (Max-Age=0):
(let clr (call guard::session_clear_header "__Host-sid" true))
```

---

## 3. Fail-Closed Route Guards (`require_session`, `require_csrf`, `require_cel_policy`)

Route guards short-circuit immediately on failure—emitting the right negotiated response (`303`/`Pave-Redirect` vs RFC 9457 `401`/`403` `application/problem+json`) so handlers stay clean and fail-closed:

```lisp
; 1. Require authenticated session:
;    - Browser / Pave request -> 303 See Other or Pave-Redirect to "/login"
;    - Accept: application/json -> 401 Unauthorized RFC 9457 application/problem+json
(let sess (call guard::require_session res req session_key "__Host-sid" now "/login"))
(if (not (get sess ok)) (then (ret unit)))

; 2. Require session-bound CSRF token on mutating methods (GET/HEAD/OPTIONS pass automatically):
;    Checks `X-CSRF-Token` header first, then `_csrf` form field, in constant time.
;    On failure -> 403 Forbidden (HTML or RFC 9457 JSON).
(if (not (call guard::require_csrf res req csrf_secret (get sess payload) now 7200))
  (then (ret unit)))

; 3. Require declarative Google CEL authorization policy:
;    Evaluates against `req.method`, `req.path`, lowercased `req.headers`, `auth.sub`, `auth.role`.
;    Fails closed with 403 Forbidden on denial or policy error.
(if (not (call guard::require_cel_policy res req
           "auth.role == 'admin' || (req.method == 'GET' && auth.sub != '')"
           user_sub user_role))
  (then (ret unit)))
```

---

## 4. Zero-Boilerplate CSRF with `ext/pave/client`

Mint a session-bound HMAC-SHA256 CSRF token when rendering your layout and emit `<meta name="csrf-token" ...>` (and optionally `<input type="hidden" name="_csrf" ...>` for progressive enhancement without JS):

```lisp
(let tok      (call guard::csrf_mint_for_session csrf_secret (get sess payload) now))
(let meta_tag (call guard::csrf_meta_tag tok))     ; <meta name="csrf-token" content="...">
(let hid_in   (call guard::csrf_hidden_input tok)) ; <input type="hidden" name="_csrf" value="...">
```

When `meta_tag` is rendered in `<head>`, **`ext/pave/client` automatically reads `<meta name="csrf-token">` and attaches `X-CSRF-Token` to every mutating Pave request (`POST`, `PUT`, `PATCH`, `DELETE`)**—zero per-form JavaScript or manual header wiring needed.

---

## 5. Strict Nonce-Based Content-Security-Policy (CSP)

Eliminate `'unsafe-inline'` completely by generating a fresh 128-bit Base64URL CSPRNG nonce per HTML response and binding it to both the `Content-Security-Policy` header and `pave_client_script_tag_nonce`:

```lisp
(use std/http/server as srv)
(use ext/pave/guard as guard)
(use ext/pave/hyper as hyper)

(let nonce  (call guard::csp_nonce))
(let csp    (call guard::csp_header_with_nonce nonce "img-src 'self' data:"))
(let script (call hyper::pave_client_script_tag_nonce nonce))
; `csp` automatically allows `'nonce-<nonce>'` and `'wasm-unsafe-eval'` (for Wasm instantiation)
; while locking `object-src 'none'` and `frame-ancestors 'none'` and sanitizing CR/LF.

(let html (call v_index::render title script))
(let env  (call srv::with_header (call srv::ok_html html) "Content-Security-Policy" csp))
(do (call app::res_send_envelope res env))
```

---

## 6. Live Reference Implementation: Google OAuth 2.0 / OIDC in `examples/notes`

[`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes) (`notes/auth`) ships a complete, verified **Sign in with Google** integration built on `ext/auth/oauth2` + `ext/pave/{guard,flash,hyper}` over pure-Terrane TLS 1.3 (zero OpenSSL, zero `http` host capability):

- **`GET /auth/google`:** Generates CSPRNG `state`, OIDC `nonce`, and RFC 7636 PKCE `S256` (`pkce_generate`), seals them in an encrypted `HttpOnly` `__notes_oauth` cookie (10-minute TTL), and redirects to Google's authorization endpoint.
- **`GET /auth/google/callback`:** Validates `state` in constant time, exchanges the code with `code_verifier` at `https://oauth2.googleapis.com/token`, fetches `https://www.googleapis.com/oauth2/v3/certs` over pure-Terrane TLS 1.3, verifies the RS256 ID-token signature + `iss`/`aud`/`exp`/`nonce`, seals `{"sub","email","name"}` into `__notes_sid`, attaches a one-shot flash banner, and redirects to `/`.
- **Protected UI:** Every page embeds `<meta name="csrf-token">` + a fresh CSP nonce (`csp_nonce` + `pave_client_script_tag_nonce`), enforces `require_session` + `require_csrf`, and exposes `GET /auth/me` and `POST /auth/logout`.

Run it locally with your Google Cloud OAuth Web Client (Authorized redirect URI `http://127.0.0.1:8080/auth/google/callback`):

```bash
GOOGLE_CLIENT_ID="your-id.apps.googleusercontent.com" \
GOOGLE_CLIENT_SECRET="GOCSPX-your-secret" \
terrane run examples/notes/main.trn.v.md -- --port 8080
```

## 7. Enterprise Auth & TLS Extensions

When you need federated identity or direct TLS termination alongside Pave, compose `plates/ext/auth/` and `plates/ext/tls/`:
- **JWT / JWKS (`ext/auth/jwt`):** RS256, ES256, and EdDSA verification with automatic `kid` lookup.
- **OAuth2 / OIDC (`ext/auth/oauth2`):** Authorization Code + PKCE (`S256`), token exchange, JWKS fetching, and OIDC ID-token verification.
- **Azure Entra Workload Identity & Managed Identity (`ext/auth/entra`):** Token acquisition for Azure SQL, PostgreSQL, Cosmos DB, and Storage without static secrets.
- **TLS 1.3 (`ext/tls/conn`):** Pure-Terrane TLS 1.3 server/client transport with ALPN, SNI, and mTLS.

---

**Previous:** [[Forms, Data Binding & Flash|Pave-Forms-Data-Binding-and-Flash]] · **Next:** [[Real-Time SSE, WebSockets & PubSub|Pave-Realtime-SSE-and-WebSockets]]
