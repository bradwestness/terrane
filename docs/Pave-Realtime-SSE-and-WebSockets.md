# Pave: Real-Time SSE, WebSockets & Topic PubSub

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

Pave supports live Server-Sent Events (SSE) and full-duplex RFC 6455 WebSockets directly on **`ext/http/app`** via socket hijacking (`res_hijack`, `res_upgrade_sse`, `res_upgrade_ws_app`) paired with **`ext/pave/pubsub`**—a bounded, Z3-verified in-process topic PubSub hub with automatic dead-socket reaping.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. How Socket Hijacking Works on `ext/http/app`

Normal HTTP/1.1 requests are managed by `ext/http/app`'s `ConnPool` (`epoll`/`kqueue`/`io_uring` keep-alive loop). When a handler upgrades a connection to SSE or WebSockets:

1. `app::res_upgrade_sse(res)` writes `HTTP/1.1 200 OK` + `Content-Type: text/event-stream`, `Cache-Control: no-cache`, `Connection: keep-alive`, `X-Accel-Buffering: no` directly to `res.cfd`, sets `res.state = 2`, and returns the live socket `cfd`.
2. `pubsub::res_upgrade_ws_app(res, req, protocol)` validates the RFC 6455 `Upgrade: websocket` / `Sec-WebSocket-Key` / `Sec-WebSocket-Version: 13` headers, calls `app::res_hijack(res)`, writes `101 Switching Protocols` + SHA-1 `Sec-WebSocket-Accept`, and returns an active `ext/http/ws::WsConn` (or writes `400 Bad Request` on invalid handshakes).
3. When the handler returns, `ext/http/app` sees the hijacked state and calls `ext/http/server::pool_detach_slot`—removing the slot from the HTTP keep-alive pool **without closing `cfd`**, so normal HTTP traffic continues serving cleanly alongside long-lived SSE and WebSocket streams.

---

## 2. Bounded In-Process Topic PubSub (`ext/pave/pubsub`)

`PubSubHub` (`PUBSUB_MAX_SUBS = 256`, topic names up to `64` bytes) fans out formatted SSE events, SSE keep-alive heartbeats, and unmasked RFC 6455 WebSocket text frames across arbitrary topics—and automatically evicts and closes disconnected sockets whenever a write fails.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/app as app)
(use ext/pave/pubsub as pubsub)

; Allocate PubSubHub once before entering serve_app_listener (outer arena, safe across arena_scope):
(let hub (call pubsub::pubsub_new))

; Capture `hub` in your AppHandler closure:
(let handler (lambda app::AppHandler (cap (hub pubsub::PubSubHub))
  (params (ref req app::Request) (mut res app::Response))

  ; 1. SSE subscription endpoint: GET /rooms/:room/events
  (if (call app::req_is req "GET" "/events")
    (then
      (let cfd (call app::res_upgrade_sse res))
      (if (ge cfd 0)
        (then (let _slot (call pubsub::pubsub_subscribe hub "chat" cfd pubsub::PUBSUB_SSE))))
      (ret unit)))

  ; 2. WebSocket subscription endpoint: GET /ws
  (if (call app::req_is req "GET" "/ws")
    (then
      (let wc (call pubsub::res_upgrade_ws_app res req ""))
      (if (get wc ok)
        (then (let _slot (call pubsub::pubsub_subscribe hub "chat" (get wc cfd) pubsub::PUBSUB_WS))))
      (ret unit)))

  ; 3. Publish from any HTTP mutation (POST /messages) to BOTH SSE and WebSocket listeners:
  (if (call app::req_is req "POST" "/messages")
    (then
      (let msg   (call papp::req_form_or req "text" ""))
      ; Fans out `event: message\nid: 1\ndata: <msg>\n\n` to all SSE subscribers on "chat"
      (let n_sse (call pubsub::pubsub_publish_sse hub "chat" "message" msg "1"))
      ; Fans out unmasked RFC 6455 text frame to all WS subscribers on "chat" (-1 = don't skip any slot)
      (let n_ws  (call pubsub::pubsub_publish_ws_text hub "chat" msg -1))
      (do (call app::res_html res 200 "<li>Sent</li>"))
      (ret unit)))
  ...))
```

</details>

### PubSub API Summary

| Function | Behavior |
| :--- | :--- |
| `pubsub_new() -> PubSubHub` | Allocates a bounded 256-slot hub |
| `pubsub_subscribe(hub, topic, cfd, kind) -> int` | Registers `cfd` (`PUBSUB_SSE = 0` or `PUBSUB_WS = 1`); returns slot `0..255` or `-1` |
| `pubsub_unsubscribe(hub, slot, close_fd)` | Removes `slot` and optionally closes its socket |
| `pubsub_topic_count(hub, topic) -> int` | Active subscriber count on `topic` |
| `pubsub_total_count(hub) -> int` | Total active subscribers across all topics |
| `pubsub_publish_sse(hub, topic, event, data, id) -> int` | Formats & writes WHATWG SSE event; reaps dead sockets; returns delivered count |
| `pubsub_heartbeat_sse(hub, comment) -> int` | Broadcasts `:<comment>\n\n` keep-alive to all SSE subscribers; reaps dead sockets |
| `pubsub_publish_ws_text(hub, topic, msg, skip_slot) -> int` | Broadcasts RFC 6455 text frame (pass sender's slot as `skip_slot` for echo suppression) |

---

## 3. Declarative Browser SSE with `pave-sse`

On the browser side, `ext/pave/client` natively connects to SSE endpoints with zero JavaScript—swap incoming HTML fragments straight into the DOM:

```html
<section pave-sse="/events" pave-sse-swap="message" pave-swap="beforeend" pave-sse-close="done">
  <!-- Incoming `event: message` HTML payloads are appended here automatically -->
</section>
```

Because `ext/pave/pubsub::pubsub_publish_sse` can broadcast rendered compiled-view HTML (`v_row::render(...)`) as the SSE `data`, you get live, multiplayer-style UI updates with 100% server-rendered, XSS-safe templates.

---

## 4. Full-Duplex WebSocket Loops

If you need bidirectional client-to-server WebSocket frames (not just server push), call `pubsub::res_upgrade_ws_app` to get `ws::WsConn` and read/write frames via `ext/http/ws`:
- `ws::ws_recv(conn, max_bytes)` — Handles fragmentation reassembly, unmasking, `PING`/`PONG`, and `CLOSE` control frames automatically.
- `ws::ws_send_text(conn, text)` / `ws::ws_send_binary(conn, data)` — Sends RFC 6455 frames.
- `ws::ws_close(conn, 1000, "bye")` — Clean close handshake.

> **Tree-shaking bonus:** `ext/pave/pubsub` links only `ext/tls/conn::tls_empty_conn` (`18.2 KB` total Wasm), so cleartext WebSocket servers pay zero TLS 1.3 handshake code size unless you explicitly import `ext/tls/conn::tls_connect` or `tls_accept`.

---

## 5. Single-Worker vs Multi-Node Scaling

- **Single-process in-process PubSub:** Pass `workers = 1` to `app::serve_app_listener` so all HTTP requests, SSE streams, and WebSocket upgrades share the same `PubSubHub` instance without cross-thread locking.
- **Multi-worker / multi-node fan-out:** Pair `ext/pave/pubsub` with **`ext/redis`** (Redis Pub/Sub), **`ext/nats`** (NATS Core / JetStream), or **`ext/kafka`** so each worker/node bridges cluster-wide messages to its local `PubSubHub` subscribers.

---

**Previous:** [[Auth, Sessions, CSRF & Policies|Pave-Auth-Security-and-Policies]] · **Next:** [[Persistence, Observability & Testing|Pave-Data-Persistence-Observability-and-Testing]]
