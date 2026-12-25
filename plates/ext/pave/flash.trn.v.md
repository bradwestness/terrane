# ext/pave/flash

One-shot authenticated-encrypted HTTP flash cookies (`__pave_flash`) built on `ext/auth/session`
(HKDF-SHA256 + ChaCha20-Poly1305 AEAD, 5-minute TTL, `HttpOnly; SameSite=Lax`, zero crypto
duplication) with XSS-safe HTML rendering (`Only: alloc, rng`).

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/auth` (allow: `alloc, rng`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- One-shot ChaCha20-Poly1305 AEAD flash cookies (`__pave_flash`). Prefer `flash_read_cookie(ext/http/app::req_header_bytes(req, "cookie"), secret, now_s)` on `ext/http/app` handlers and clear with `res_set_cookie(res, flash_clear_cookie(secure))`.

## Behavior

### `flash_set_cookie(secret: bytes, level: bytes, message: bytes, now_sec: int, secure: bool) -> bytes`

Seals `(level, message)` into a hardened `Set-Cookie` header value for `__pave_flash` expiring in
300 seconds (neutralizing unrecognized levels to `"info"` and capping message length to 2048 bytes).

- Given `len(secret) >= 16`
- Returns `len(result) >= 16`

### `flash_clear_cookie(secure: bool) -> bytes`

Returns a `Set-Cookie` header value immediately expiring `__pave_flash` (`Max-Age=0`).

- Returns `len(result) >= 16`

### `flash_read_cookie(secret: bytes, cookie_header: bytes, now_sec: int) -> FlashMsg`

Extracts and authenticates `__pave_flash` directly from a raw `Cookie` header value (e.g.
`ext/http/app::req_header_bytes(req, "cookie")`) without building a synthetic header string.

- Unchecked: `authenticates and decrypts AEAD flash cookie from raw Cookie header value`

### `flash_read(secret: bytes, req_headers: bytes, now_sec: int) -> FlashMsg`

Extracts and authenticates `__pave_flash` from normalized `req_headers` (`Cookie:`), returning
`FlashMsg { ok: true, level, message }` on valid unexpired tokens or `ok: false` when absent,
tampered, or expired.

- Unchecked: `authenticates and decrypts AEAD flash cookie from normalized HTTP headers`

### `flash_attach(resp: bytes, secret: bytes, level: bytes, message: bytes, now_sec: int, secure: bool) -> bytes`

Attaches a sealed `Set-Cookie: __pave_flash=...` header to HTTP response envelope `resp` (typically
a `303 See Other` or `Pave-Redirect`).

- Given `len(secret) >= 16`
- Returns `len(result) >= len(resp)`

### `flash_consume_resp(resp: bytes, secure: bool) -> bytes`

Attaches a `Set-Cookie` clear header to `resp` so a displayed flash message is strictly one-shot.

- Returns `len(result) >= len(resp)`

### `flash_render_html(f: FlashMsg) -> bytes`

Renders an XSS-escaped `<div class="pave-flash pave-flash-<level>" role="status">...</div>` banner
when `f.ok` is `true`, or empty bytes otherwise.

- Returns `(f.ok == true and len(result) > 0) or (f.ok == false and len(result) == 0)`
