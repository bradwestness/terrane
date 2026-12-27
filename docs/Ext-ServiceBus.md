# Azure Service Bus (`ext/servicebus`)

**`ext/servicebus`** is Terrane's pure-Terrane, zero-C-dependency, Z3-verified **Azure Service Bus** client speaking **OASIS AMQP 1.0** over cleartext TCP (`5672`, local Azure Service Bus Emulator) and RFC 8446 TLS 1.3 (`5671`, Azure Service Bus Cloud `*.servicebus.windows.net`).

It plugs directly into **[[Weir|Weir]]** via **`ext/weir/conn_servicebus`** and ships with real-image multi-container **Testcontainers** support (`ext/testcontainers/runtime::tc_with_servicebus` / `tc_start_servicebus` + `integration/containers/servicebus`).

---

## Capabilities & Features

- **Zero-C-dependency OASIS AMQP 1.0 wire engine (`ext/servicebus/{amqp1_codec,wire,session,client}`):** Full framing, primitive/compound/described type codecs, `O(N)` high-nibble value skipper, SASL (`MSSBCBS` / `ANONYMOUS`), `Open`, `Begin`, `Attach`, `Flow`, `Transfer`, `Disposition`, `Detach`, and `Close`.
- **Azure Service Bus Authentication (`ext/servicebus/auth` + `$cbs`):**
  - Standard connection string parser (`sb_config_from_connection_string`) automatically selecting TLS 1.3 (`5671`) for `sb://*.servicebus.windows.net` and cleartext TCP (`5672`) for `UseDevelopmentEmulator=true;` / `amqp://`.
  - Pure-Terrane RFC 2104 HMAC-SHA256 Shared Access Signature (`SharedAccessSignature`) signing over `$cbs` `put-token` (`servicebus.windows.net:sastoken`).
  - Microsoft Entra ID / OAuth2 Bearer JWT authentication via `sb_config_with_bearer_token(cfg, jwt)` (`type = "jwt"`).
- **Queues, Topics, Subscriptions, Session Mode & Dead-Letter Queues:**
  - `sb_send`, `sb_send_with_props`, and `sb_send_session` (AMQP `Properties`: `message-id`, `subject`, `correlation-id`, `content-type`, `group-id` = `SessionId` + custom `ApplicationProperties` for Service Bus Subscription Correlation/SQL filters).
  - Standard Peek-Lock receive (`sb_receive`) AND **Session Mode** (`sb_receive_session` over `RequiresSession: true` Queues and Topic Subscriptions using `com.microsoft:session-filter` for both pinned `session_id` locking and accept-next-available `""` -> `null`, plus `sb_active_session_id` and `sb_release_session`).
  - Explicit settlement: `sb_complete` (`Accepted`), `sb_abandon` (`Modified(delivery-failed=true)` for immediate redelivery), and `sb_dead_letter` (`Rejected(com.microsoft:dead-letter)` moving the message to `<entity>/$deadletterqueue`).
  - Path helpers `sb_subscription_path(topic, sub)` (`<topic>/Subscriptions/<sub>`) and `sb_dlq_path(entity)` (`<entity>/$deadletterqueue`).
  - `sb_receive_cel` for client-side `ext/cel/eval` JSON message filtering.

---

## Quick Example: Queue & Topic Send/Receive

```lisp
(use ext/tls/conn as tls)
(use ext/servicebus/auth as au)
(use ext/servicebus/client as sbc)

(let cfg (call sbc::sb_config_from_connection_string
  "Endpoint=sb://myns.servicebus.windows.net/;SharedAccessKeyName=RootManageSharedAccessKey;SharedAccessKey=SECRET;"
  (call tls::tls_config_default)))

; Optional: authenticate via Microsoft Entra ID bearer JWT instead of SAS key
; (let cfg (call sbc::sb_config_with_bearer_token cfg entra_jwt))

(let_mut conn (call sbc::sb_connect cfg))
(let _ok (call sbc::sb_send_with_props conn "orders-topic" "ord-101" "order.created" "corr-1"
               "application/json" "region=us\ntier=vip" "{\"id\":\"ord-101\",\"total\":125}"))

(let sub (call au::sb_subscription_path "orders-topic" "billing-sub"))
(let msg (call sbc::sb_receive conn sub 3000))
(if (get msg ok)
  (then (let _c (call sbc::sb_complete conn (get msg delivery_id)))))

; Session Mode (RequiresSession: true Queue or Topic Subscription):
; Send with SessionId ("ord-77"), then accept next available session ("") in FIFO order
(let _ok2 (call sbc::sb_send_session conn "session-queue" "ord-77" "ord-102" "step.1" "corr-2"
                "application/json" "" "{\"step\":1}"))
(let smsg (call sbc::sb_receive_session conn "session-queue" "" 3000))
(if (get smsg ok)
  (then (let _sc (call sbc::sb_complete conn (get smsg delivery_id)))))
(let _rel (call sbc::sb_release_session conn))
(do (call sbc::sb_close conn))
```

---

## Using Azure Service Bus with Weir (`ext/weir/conn_servicebus`)

Wire any standard or **Session-enabled** (`RequiresSession: true`) Azure Service Bus Queue or Topic Subscription into a fault-isolated `WeirHost` worker with `ext/weir/conn_servicebus`:

```lisp
(use ext/weir/envelope as env)
(use ext/weir/host as wh)
(use ext/weir/conn_servicebus as csb)

; Standard Queue/Topic sink (or servicebus_session_sink_write for session-scoped out_key -> SessionId)
(let sb_sink (call csb::servicebus_sink_write cfg "routed-orders" "application/json"))
(let sb_sess_sink (call csb::servicebus_session_sink_write cfg "session-out-queue" "application/json"))
(let _sidx (call wh::weir_host_register_sink h "sb_out" env::SINK_SERVICEBUS false policy))

; Spawn an isolated Peek-Lock consumer thread for a standard Subscription...
(let ing (call wh::weir_host_ingestor h))
(let sub (call au::sb_subscription_path "orders-topic" "weir-sub"))
(let _w1 (call wh::weir_host_spawn_source h "sb-orders" "sig_orders" env::SRC_SERVICEBUS sub policy
           (call csb::servicebus_source_poll ing cfg sub "sig_orders" 500)))

; ...or a Session Mode FIFO consumer (pass "" to accept the next available session!)
(let ssub (call au::sb_subscription_path "orders-topic" "session-sub"))
(let _w2 (call wh::weir_host_spawn_source h "sb-sess-orders" "sig_orders" env::SRC_SERVICEBUS ssub policy
           (call csb::servicebus_session_source_poll ing cfg ssub "" "sig_orders" 500)))
```

- On successful valve ingestion (`ingest(ev) >= 0`), `servicebus_source_poll` / `servicebus_session_source_poll` calls `sb_complete`.
- In Session Mode, `servicebus_session_source_poll` drains consecutive messages of the locked session in strict FIFO order (passing `session_id` in `SignalEnvelope.key` and `x-sb-session-id=<id>` in `headers_kv`), then releases the session lock cleanly when drained.
- On routing failure, it calls `sb_abandon` and returns `STEP_TRANSIENT` (`-1`).
- On broker disconnect or timeout, `WeirHost` applies per-worker full-jitter exponential backoff and circuit-breaker `HALF_OPEN` auto-recovery without impacting sibling Kafka/AMQP/NATS workers or your HTTP API.

---

## Local Testing with the Azure Service Bus Emulator Container

Terrane's **`ext/testcontainers`** plate orchestrates Microsoft's official `mcr.microsoft.com/azure-messaging/servicebus-emulator:latest` alongside `mcr.microsoft.com/mssql/server:2022-latest` on an ephemeral Docker/Podman bridge network—supporting both the built-in default entities (`tc_start_servicebus` / `tc_with_servicebus`) and custom `Config.json` mounts (`tc_start_servicebus_with_config(host_config_path)`) for `RequiresSession: true` Queues and Subscriptions:

```bash
# Run the full real-container Service Bus + Weir integration suite locally (Docker or Podman)
terrane run integration/containers/servicebus

# Or force Podman explicitly
TERRANE_CONTAINER_CLI=podman terrane run integration/containers/servicebus
```

In your own Terrane test suites, use `ext/testcontainers/runtime::tc_with_servicebus` (or `tc_start_servicebus` / `tc_stop_servicebus` for `async` Weir/Pave tests) to spin up and automatically tear down the emulator stack on ephemeral loopback ports.
