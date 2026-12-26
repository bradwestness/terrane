# HTTP, TLS 1.3, gRPC & Compression

Terrane ships a complete, pure-Terrane networking stack with **zero OpenSSL, curl, or libuv dependencies**: a multi-core zero-allocation HTTP/1.1 app runtime (`ext/http/app`), an ergonomic HTTP/1.1 + HTTP/2 client (`ext/http/client`), full RFC 9113 HTTP/2 (`h2_client`/`h2_server`), streaming SSE/multipart & WebSockets (`stream`/`ws`), RFC 8446 **TLS 1.3** (`ext/tls`), **gRPC-over-HTTP/2** (`ext/grpc`), and opt-in RFC 7932 **Brotli** (`ext/brotli`).

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/http/app` | `alloc, async, clock, fs, io, net, rng` | Multi-core `SO_REUSEPORT` + `epoll`/`kqueue`/`io_uring` HTTP/1.1 runtime with zero-copy `Request`, reusable `Response` writers, static `sendfile`, and per-request `arena_scope` |
| `ext/http/client` | `alloc, clock, rng, fs, net` | Ergonomic HTTP/1.1 + HTTP/2 (ALPN `"h2"`) + TLS 1.3 + mTLS client with retries, circuit breaker, and response decompression (pure `net` — no `http` cap needed) |
| `ext/http/middleware` | `alloc` | Pure middleware: security headers, CORS, Bearer auth, negotiated `zstd`/`gzip`/`deflate` compression, and access log formatting |
| `ext/http/server` | `alloc, io, clock, fs, net` | Low-level listener (`bind_reuseport`), `ConnPool` (`epoll`/`kqueue`/`io_uring`), and `sendfile_all` |
| `ext/http/stream` | `alloc, fs, net` | Streaming chunked/fixed HTTP bodies, Server-Sent Events (`sse_begin`, `sse_send`, `sse_client_open`), and RFC 7578 `multipart/form-data` |
| `ext/http/ws` | `alloc, clock, fs, net, rng` | Full-duplex RFC 6455 WebSockets over `ws://` and TLS 1.3 `wss://` (client & server) |
| `ext/http/h2_client` / `h2_server` | `alloc, clock, fs, net, rng` | Direct RFC 9113 HTTP/2 multiplexed client and server (`h2c` and TLS 1.3 ALPN `"h2"`) |
| `ext/http/brotli` | `alloc, net` | Opt-in `ext/http/app` response helper negotiating `br` then `gzip` with reusable `BrotliScratch` |
| `ext/brotli/codec` | `alloc` | Opt-in RFC 7932 Brotli compressor & decompressor (`122 KB` static dictionary only linked when imported) |
| `ext/tls/conn` | `alloc, clock, fs, net, rng` | Pure-Terrane RFC 8446 TLS 1.3 client & server handshakes, ALPN, mTLS, custom CA, and OS root CA verification |
| `ext/tls/https` | `alloc, clock, fs, net, rng` | Persistent HTTPS/1.1 keep-alive client over `ext/tls/conn` |
| `ext/grpc/{client,server,frame}` | `alloc, clock, fs, net, rng` | Unary + server/client/bidi streaming gRPC over HTTP/2 (`h2c` & TLS), compression, deadlines, W3C trace propagation, Health Checking & Server Reflection |

---

## 1. Multi-Core HTTP/1.1 Server (`ext/http/app`)

Start all new HTTP APIs, webhooks, and Pave apps with `ext/http/app`. It runs `SO_REUSEPORT` workers over `epoll`/`kqueue`/`io_uring` with pipelined batching, reusable per-worker `JsonBuilder`/`StrBuf`/`DeflateScratch`/`hdr_buf` buffers, lazy `4 MiB` large-request handling, and automatic per-request `(arena_scope ...)` reclamation.

### Spec Dependencies

```markdown
## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
```

### Zero-Allocation Handler & Startup

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(module my_api/main
  (use std/json/builder as jb)
  (use ext/http/app as app)
  (use ext/http/server as xsrv)

  (struct ApiCtx
    (field greeting bytes))

  (fn handle
    (params (mut ctx ApiCtx) (ref req app::Request) (mut res app::Response))
    (eff alloc clock fs io net rng)
    (ret unit)
    (body
      (if (call app::req_is req "GET" "/health")
        (then
          (do (call app::res_text res 200 "ok"))
          (ret unit)))
      (if (and (call app::req_method_is req "GET")
               (call app::req_path_starts_with req "/users/"))
        (then
          (let id (call app::req_path_suffix req "/users/"))
          (let limit (call app::req_query_i64 req "limit" 20))
          (let b (call app::res_jb res))
          (do (call jb::json_begin_object b))
          (do (call jb::json_field_str b "id" id))
          (do (call jb::json_field_str b "greeting" (get ctx greeting)))
          (do (call jb::json_field_i64 b "limit" limit))
          (do (call jb::json_end_object b))
          ; Custom headers use the worker's 4 KiB hdr_buf with zero allocation
          (do (call app::res_header res "Cache-Control" "no-store"))
          (do (call app::res_send_jb_auto_gzip res req 200 b))
          (ret unit)))
      (do (call app::res_text res 404 "not found"))
      (ret unit)))

  (fn serve
    (params (ref host bytes) (val port i64))
    (eff alloc async clock fs io net rng)
    (ret i64)
    (body
      (let ctx (new ApiCtx "hello"))
      (let handler (closure app::AppHandler handle ctx))
      ; Use workers=0 to auto-detect CPU cores, or bind_reuseport + serve_app_listener for --port 0
      (ret (call app::serve_app host port 0 false handler))))
)
```

</details>

### Key `ext/http/app` Helpers

- **Zero-copy `Request` inspection:** `req_is`, `req_method_is`, `req_path_is`, `req_path_starts_with`, `req_path_suffix`, `req_method_bytes`, `req_path_bytes`, `req_target_bytes`, `req_headers_bytes` (raw header block for bridging into `ext/http/middleware`), `req_header_bytes`, `req_query_i64`, `req_accepts_encoding`, `req_body_decoded`.
- **Reusable `Response` writers:** `res_text`, `res_i64`, `res_empty`, `res_json`, `res_html`, `res_jb` + `res_send_jb` / `res_send_jb_auto_gzip`, `res_sb` + `res_send_sb`, `res_header`, `res_set_cookie`, `res_redirect_status`, `res_send_envelope`, `res_static_file` (traversal-safe kernel `sendfile` + `.br`/`.gz`).
- **Entrypoints:**
  - `serve_app(host, port, workers, use_uring, handler)` — one-call multi-core server (`workers <= 0` auto-detects cores).
  - `serve_app_listener(host, lfd0, port, workers, use_uring, handler)` — bring your own `ext/http/server::bind_reuseport(host, 0)` listener so you can log the ephemeral port before serving.
  - `app_worker_run(...)` — run inside a custom OS thread when each worker owns a dedicated mutable resource (such as a per-worker PostgreSQL or SQLite connection).
  - `app_worker_run_with_io(pool, own_lfd, stop_flag, handler, on_ext_fd, on_tick)` — run `ext/http/app` over a caller-configured `ConnPool` with protocol-agnostic external backend FD multiplexing (`ext/http/server::pool_watch_fd`/`pool_mod_fd`/`pool_unwatch_fd` using tags `<= -100`, FIFO `PendingQueue`, ABA-safe `pool_slot_token`/`pool_write_slot_response`, and `res_slot`/`res_slot_token`/`res_defer`) for non-blocking PostgreSQL, Redis, Kafka, NATS, or upstream HTTP proxy pipelining.
- **Socket hijack:** `res_hijack(res)` and `res_upgrade_sse(res)` detach the live TCP `fd` from the keep-alive loop for SSE or WebSockets.

---

## 2. Outbound HTTP/1.1 & HTTP/2 Client (`ext/http/client`)

`ext/http/client` runs natively over `ext/tls/conn` and `std/http/fetch` with **only `alloc, clock, rng, fs, net`** (no `http` host capability required), so any `ext/http/app` handler can make outbound REST, webhook, or OIDC calls directly.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/client as hc)
(use ext/resilience/breaker as brk)

(fn fetch_profile
  (params (ref token bytes) (mut cb brk::CircuitBreaker))
  (eff alloc clock rng fs net)
  (ret bytes)
  (body
    (let c0 (call hc::client_new "https://api.example.com"))
    (let c1 (call hc::client_with_timeouts c0 3000 10000))
    (let c2 (call hc::client_with_bearer c1 token))
    (let c3 (call hc::client_with_retry c2 3 100 2000 true))
    (let c4 (call hc::client_with_http2 c3 true))
    (let r (call hc::client_send_with_breaker c4 cb "GET" "/v1/me" "" ""))
    (if (and (get r ok) (eq (get r status) 200))
      (then (ret (get r body))))
    (ret "")))
```

</details>

- **Custom CA / mTLS:** chain `client_with_ca_pem(c, ca_pem)` and `client_with_mtls(c, cert_pem, key_pem)`.
- **Convenience helpers:** `client_get`, `client_get_json`, `client_post_json`, `client_with_request_compression`, `client_with_max_decompress`.

---

## 3. Pure HTTP Middleware (`ext/http/middleware`) & Opt-In Brotli (`ext/brotli`)

`ext/http/middleware` is `Only: alloc` and wraps `std/http/server` response envelopes (bridgeable into `ext/http/app` via `req_headers_bytes` + `res_send_envelope`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/middleware as mw)

; Combine security headers, negotiated zstd/gzip/deflate compression, and CORS
(let cfg0 (call mw::server_mw_new mw::MW_DEFAULT_SERVER))
(let cfg1 (call mw::server_mw_with_cors cfg0 "https://app.example.com"))
(let cfg2 (call mw::server_mw_with_min_compress cfg1 256))
(let out_env (call mw::apply_server_middleware cfg2 req_headers raw_env))
```

</details>

### Opt-In Brotli (`ext/brotli/codec` & `ext/http/brotli`)

Brotli's `122 KB` static dictionary is only compiled into your binary if you import `ext/brotli`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/app as app)
(use ext/http/brotli as hbr)

; Allocate once per worker outside arena_scope:
(let br_sc (call hbr::brotli_scratch_new))
; Inside handler (negotiates br > gzip > identity automatically):
(do (call hbr::res_send_jb_auto_compress res req 200 b br_sc))
```

</details>

---

## 4. Pure-Terrane TLS 1.3 (`ext/tls`)

`ext/tls/conn` implements RFC 8446 TLS 1.3 (`TLS_AES_128_GCM_SHA256`, `TLS_CHACHA20_POLY1305_SHA256`, `X25519` + `P-256`, `ECDSA-P256`/`P384`/`Ed25519`/`RSA-PSS`, ALPN, and mutual TLS) with OS CA verification (`ext/tls/verify::load_os_ca_bundle`).

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/tls/conn as tls)
(use ext/tls/https as https)

; Client with ALPN + custom CA + mTLS
(let cfg0 (call tls::tls_config_default))
(let cfg1 (call tls::tls_config_with_alpn cfg0 "h2,http/1.1"))
(let cfg2 (call tls::tls_config_with_ca_pem cfg1 ca_pem))
(let cfg3 (call tls::tls_config_with_identity cfg2 client_cert_pem client_key_pem))
(let cfg4 (call tls::tls_config_with_timeouts cfg3 5000 10000))

; Persistent HTTPS/1.1 connection
(let hc (call https::https_connect "api.example.com" 443 cfg4))
(let resp (call https::https_request hc "GET" "/status" "" ""))
(do (call https::https_close hc))

; Server-side TLS 1.3 accept with mandatory client certificate (mTLS)
(let scfg0 (call tls::tls_config_with_identity (call tls::tls_config_default) srv_cert srv_key))
(let scfg1 (call tls::tls_config_with_ca_pem scfg0 client_ca_pem))
(let scfg2 (call tls::tls_config_with_require_client_cert scfg1 true))
(let conn (call tls::tls_accept listen_fd scfg2))
```

</details>

---

## 5. Streaming SSE, Multipart & WebSockets (`ext/http/stream`, `ext/http/ws`)

### Server-Sent Events & Multipart (`ext/http/stream`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/app as app)
(use ext/http/stream as st)

; Server: hijack from ext/http/app and emit SSE events
(let fd (call app::res_upgrade_sse res))
(let sr (call st::sse_begin fd ""))
(do (call st::sse_send sr "tick" "{\"n\":1}" "1" 3000))

; Client: consume an SSE stream
(let sc (call st::sse_client_open "127.0.0.1" 8080 "/events" "" 3000 10000))
(let ev (call st::sse_client_next sc))
(do (call st::sse_client_close sc))
```

</details>

For higher-level SSE/WebSocket topic fan-out inside Pave apps, see [[Real-Time SSE, WebSockets & PubSub|Pave-Realtime-SSE-and-WebSockets]].

### WebSockets (`ext/http/ws`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/ws as ws)
(use ext/tls/conn as tls)

; Outbound wss:// WebSocket client over TLS 1.3
(let cfg (call tls::tls_config_default))
(let conn (call ws::ws_connect_tls "jetstream.example.com" 443 "/subscribe" "" cfg))
(do (call ws::ws_send_text conn "{\"op\":\"ping\"}"))
(let msg (call ws::ws_recv conn 1048576))
(do (call ws::ws_send_close conn 1000 "bye"))
(do (call ws::ws_close conn))
```

</details>

---

## 6. Direct HTTP/2 (`ext/http/h2_client`, `ext/http/h2_server`) & gRPC (`ext/grpc`)

### Declarative `.proto` Synthesis (`## Grpc`)

Declare `.proto` schemas directly in `_plate.trn.v.md` so the compiler synthesizes verified Protobuf v3 codecs (`<plate>/grpc`) and a service dispatcher (`<plate>/grpc_server::grpc_dispatch`) with automatic Health Checking (`grpc.health.v1.Health/Check`) and Server Reflection (`grpc.reflection.v1.ServerReflection/ServerReflectionInfo`):

```markdown
## Grpc
- `proto/greeter.proto`
- `greeter.Greeter/SayHello` -> `handlers::say_hello`
```

### gRPC Client & Server (`ext/grpc/client`, `ext/grpc/server`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/grpc/client as gc)
(use ext/grpc/server as gs)
(use ext/grpc/frame as gf)
(use ext/tls/conn as tls)

; Client: TLS 1.3 ALPN "h2" unary call with timeout, zstd compression, and W3C traceparent
(let tcfg (call tls::tls_config_with_alpn (call tls::tls_config_default) "h2"))
(let cli (call gc::grpc_connect_tls "grpc.example.com" 443 tcfg))
(let o0 (call gc::grpc_opts_with_timeout (call gc::grpc_opts_default) 5000))
(let o1 (call gc::grpc_opts_with_compression o0 (call gf::grpc_encoding_from_name "zstd")))
(let resp (call gc::grpc_call_unary cli "/greeter.Greeter/SayHello" req_proto o1))
(let health (call gc::grpc_health_check cli "greeter.Greeter"))
(do (call gc::grpc_close cli))
```

</details>

On the server side, accept over `grpc_accept_h2c` or `grpc_accept_tls`, loop on `grpc_server_next_call`, delegate health/reflection via `grpc_handle_builtin`, and compose middleware interceptors with `grpc_chain_interceptor` + `grpc_serve_unary` (or `grpc_server_send_stream` for streaming RPCs).

---

**Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]]
