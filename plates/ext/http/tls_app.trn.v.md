# ext/http/tls_app

Opt-in Kestrel-grade multi-core TLS 1.3 + HTTP/2 (`ALPN: h2`) + HTTP/1.1 keep-alive application
server runtime for `ext/http/app::AppHandler` closures. Unifies pure-Terrane RFC 8446 TLS 1.3
(`ext/tls/conn`), RFC 9113 HTTP/2 (`ext/http/h2_server`), HTTP/1.1 keep-alive fallback, optional
HTTP/3 `Alt-Svc: h3=":<port>"; ma=86400` header advertisement, and per-connection I/O timeouts over
a single `AppHandler` callback with zero TLS dependency cost for cleartext `ext/http/app` services.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/http` (allow: `alloc, net`)
- `std/io` (allow: `alloc, io`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max fn lines: <= 150
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Construct a `TlsAppConfig` via `tls_app_config(cert_pem, key_pem)` and optionally chain `tls_app_config_with_alpn`, `tls_app_config_with_alt_svc_h3`, or `tls_app_config_with_timeout`, then call `serve_app_tls` or `serve_app_tls_listener` with the same `ext/http/app::AppHandler` used for cleartext HTTP/1.1.
- Existing `AppHandler` callbacks (including Pave views, `res_html_auto_gzip`, `res_json`, `res_header`, `res_set_cookie`, and `res_send_envelope`) work identically over both HTTP/2 and HTTP/1.1 over TLS 1.3.

## Behavior

### `tls_app_config(cert_pem: bytes, key_pem: bytes) -> TlsAppConfig`

Creates a default `TlsAppConfig` using server certificate chain `cert_pem` and private key
`key_pem`, offering ALPN `"h2,http/1.1"`, `alt_svc_port = 0`, `io_timeout_ms = 15000`, and
`max_reqs_per_conn = 1000`.

- Returns `result.alt_svc_port == 0 and result.io_timeout_ms == 15000 and result.max_reqs_per_conn == 1000`

### `tls_app_config_with_alpn(cfg: TlsAppConfig, alpn_csv: bytes) -> TlsAppConfig`

Returns a copy of `cfg` with negotiated ALPN protocol list set to `alpn_csv` (e.g. `"h2,http/1.1"`
or `"http/1.1"`).

- Returns `result.alt_svc_port == cfg.alt_svc_port and result.io_timeout_ms == cfg.io_timeout_ms`

### `tls_app_config_with_alt_svc_h3(cfg: TlsAppConfig, h3_port: int) -> TlsAppConfig`

Returns a copy of `cfg` advertising `Alt-Svc: h3=":<h3_port>"; ma=86400` on every served HTTP/2
and HTTP/1.1 response when `1 <= h3_port <= 65535` (or disabling it when out of range).

- Returns `result.alt_svc_port >= 0 and result.alt_svc_port <= 65535`

### `tls_app_config_with_timeout(cfg: TlsAppConfig, io_timeout_ms: int) -> TlsAppConfig`

Returns a copy of `cfg` with per-connection TLS read/write timeout clamped to `0..=600000` ms.

- Returns `result.io_timeout_ms >= 0 and result.io_timeout_ms <= 600000`

### `serve_app_tls_conn(tc: ext/tls/conn::TlsConn, cfg: TlsAppConfig, handler: ext/http/app::AppHandler) -> int`

Serves an already-handshaked TLS 1.3 connection `tc` using `handler`: dispatches multiplexed
RFC 9113 HTTP/2 requests when ALPN negotiated `"h2"`, or HTTP/1.1 keep-alive requests otherwise,
injecting `Alt-Svc: h3` when `cfg.alt_svc_port > 0`, and closes `tc` cleanly. Returns the number
of requests served (`>= 0`).

- Returns `result >= 0`
- Unchecked: `serves live TLS 1.3 HTTP/2 or HTTP/1.1 connection over net effect`

### `serve_app_tls_listener(host: bytes, lfd0: int, port: int, workers: int, cfg: TlsAppConfig, handler: ext/http/app::AppHandler) -> int`

Multi-core TLS 1.3 + HTTP/2 + HTTP/1.1 server entrypoint taking an already-bound `SO_REUSEPORT`
listener `(lfd0, port)` (e.g. from `ext/http/server::bind_reuseport`). Installs graceful
`SIGINT`/`SIGTERM` handling, spawns `workers` threads (`1..=64`; `<= 0` auto-detects CPU cores),
and serves `handler` across all cores. Does not close `lfd0`.

- Unchecked: `long-running multi-core TLS 1.3 HTTP/2 + HTTP/1.1 server over caller-owned listener`

### `serve_app_tls(host: bytes, port: int, workers: int, cfg: TlsAppConfig, handler: ext/http/app::AppHandler) -> int`

One-call multi-core TLS 1.3 + HTTP/2 + HTTP/1.1 server entrypoint binding `host:port` with
`SO_REUSEPORT` and serving `handler` via `serve_app_tls_listener`. Returns `0` on clean shutdown
or `1` on bind failure.

- Unchecked: `long-running multi-core TLS 1.3 HTTP/2 + HTTP/1.1 server entrypoint`
