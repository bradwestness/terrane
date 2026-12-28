# ext/servicebus/client

Pure-Terrane, Z3-verified **Azure Service Bus** AMQP 1.0 client over TCP (`5672`, local Azure
Service Bus Emulator) and RFC 8446 TLS 1.3 (`5671`, Azure Service Bus Cloud). Supports Azure
connection strings, HMAC-SHA256 SAS tokens & Entra ID JWT tokens over `$cbs`, Queues, Topics,
Subscriptions, application properties, Peek-Lock receive with `Complete` / `Abandon` /
`Dead-Letter` (`$deadletterqueue`), and `ext/cel/eval` JSON message filtering.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)
- `ext/servicebus/amqp1_codec` (allow: `alloc`)
- `ext/servicebus/auth` (allow: `alloc`)
- `ext/servicebus/wire` (allow: `alloc`)
- `ext/servicebus/wire_session` (allow: `alloc`)
- `ext/servicebus/session` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `sb_config_from_connection_string(conn_str, tls_config_default())` for standard Azure Service Bus or Emulator connection strings, or `sb_config_default` / `sb_config_tls` directly. Always settle Peek-Lock messages via `sb_complete`, `sb_abandon`, or `sb_dead_letter` before calling `sb_close`.

## Behavior

### `sb_config_default(host: bytes, port: int, key_name: bytes, key_value: bytes) -> ext/servicebus/session::SbConfig`
Creates a cleartext TCP Azure Service Bus configuration (e.g. local Emulator on port `5672`).
- Returns `result.port == port and not result.use_tls`

### `sb_config_tls(host: bytes, port: int, key_name: bytes, key_value: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> ext/servicebus/session::SbConfig`
Creates a TLS 1.3 (`amqps://`) Azure Service Bus configuration (e.g. Azure Cloud on port `5671`).
- Returns `result.port == port and result.use_tls`

### `sb_config_from_connection_string(conn_str: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> ext/servicebus/session::SbConfig`
Parses an Azure Service Bus connection string into a ready `SbConfig` (automatically choosing
cleartext TCP for `UseDevelopmentEmulator=true` / `amqp://` and TLS 1.3 for `sb://` / `amqps://`).
Sets `port = 0` on invalid connection strings so `sb_connect` fails closed.
- When `len(conn_str) == 0`, returns `result.port == 0`

### `sb_config_with_bearer_token(cfg: ext/servicebus/session::SbConfig, jwt_token: bytes) -> ext/servicebus/session::SbConfig`
Returns a copy of `cfg` configured to authenticate over `$cbs` using Microsoft Entra ID / OAuth2
bearer JWT (`type = "jwt"`) instead of SAS HMAC-SHA256 tokens.
- Returns `result.port == cfg.port and result.use_tls == cfg.use_tls`

### `sb_connect(cfg: ext/servicebus/session::SbConfig) -> ext/servicebus/session::SbConn`
Connects over TCP or TLS 1.3 and completes the OASIS AMQP 1.0 SASL (`MSSBCBS`/`ANONYMOUS`),
`Open`, and `Begin` handshakes. Fails closed when `cfg.port` is outside `1..=65535`.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `sb_is_open(conn: ext/servicebus/session::SbConn) -> bool`
Returns `true` iff `conn` is open.
- Returns `result == conn.ok`

### `sb_last_error(conn: ext/servicebus/session::SbConn) -> bytes`
Returns the last transport or AMQP 1.0 error recorded on `conn`.
- Unchecked: `trivial field accessor on SbConn`

### `sb_close(conn: ext/servicebus/session::SbConn) -> unit`
Sends AMQP `Close` best-effort, closes the TCP/TLS socket, and marks `conn` closed.
- Returns `not conn.ok`
- Unchecked: `performs live TCP/TLS socket teardown`

### `sb_cbs_auth(conn: ext/servicebus/session::SbConn, entity_path: bytes) -> bool`
Authorizes `entity_path` on `conn` via the `$cbs` Claims-Based Security `put-token` RPC (opening
`$cbs` links on first call) and verifies a `2xx` (`200`/`202`) status response.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 $cbs RPC; covered by E2E and container suites`

### `sb_send_with_props(conn: ext/servicebus/session::SbConn, entity_path: bytes, message_id: bytes, subject: bytes, correlation_id: bytes, content_type: bytes, app_props_kv: bytes, body: bytes) -> bool`
Sends a message with AMQP `Properties` and optional `ApplicationProperties` (`k=v\n` lines) to
Queue or Topic `entity_path`, auto-authenticating via `$cbs` and waiting for broker `Accepted`
disposition.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 send; covered by E2E and container suites`

### `sb_send(conn: ext/servicebus/session::SbConn, entity_path: bytes, message_id: bytes, content_type: bytes, body: bytes) -> bool`
Convenience wrapper around `sb_send_with_props` sending `body` to Queue or Topic `entity_path`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 send; covered by E2E and container suites`

### `sb_send_session(conn: ext/servicebus/session::SbConn, entity_path: bytes, session_id: bytes, message_id: bytes, subject: bytes, correlation_id: bytes, content_type: bytes, app_props_kv: bytes, body: bytes) -> bool`
Sends a session-scoped message (`Properties.group-id = session_id`) to a session-enabled Queue
or Topic `entity_path`, auto-authenticating via `$cbs` and waiting for broker `Accepted` disposition.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 session send; covered by E2E and container suites`

### `sb_receive(conn: ext/servicebus/session::SbConn, entity_path: bytes, timeout_ms: int) -> SbMessage`
Receives one Peek-Lock message from Queue, Topic Subscription (`<topic>/Subscriptions/<sub>`),
or Dead-Letter Queue (`<entity>/$deadletterqueue`), waiting up to `timeout_ms` ms. Returns
`ok=false, empty=true` if no message arrives within `timeout_ms` while keeping `conn` open.
- When `not conn.ok`, returns `not result.ok`

### `sb_receive_session(conn: ext/servicebus/session::SbConn, entity_path: bytes, session_id: bytes, timeout_ms: int) -> SbMessage`
Receives one Peek-Lock message from a session-enabled Queue or Topic Subscription
(`<topic>/Subscriptions/<sub>`) using `com.microsoft:session-filter`. Pass a non-empty `session_id`
to lock that exact session, or `""` to accept the next available session from the broker (with the
assigned session ID returned in `result.session_id` and `sb_active_session_id(conn)`). Reuses the
locked session link across consecutive calls until `sb_release_session(conn)` is called or the
session drains (`empty=true`).
- When `not conn.ok`, returns `not result.ok`

### `sb_active_session_id(conn: ext/servicebus/session::SbConn) -> bytes`
Returns the currently locked session ID on `conn` (or `""` if no session receiver link is active).
- Unchecked: `trivial field accessor on SbConn`

### `sb_release_session(conn: ext/servicebus/session::SbConn) -> bool`
Detaches the active session receiver link on `conn` cleanly, releasing the broker session lock so
another consumer or the next `sb_receive_session(..., "", ...)` call can accept the next session.
- When `not conn.ok`, returns `not result`
- Unchecked: `sends AMQP 1.0 Detach for active session link; covered by E2E and container suites`

### `sb_complete(conn: ext/servicebus/session::SbConn, delivery_id: int) -> bool`
Settles Peek-Lock `delivery_id` as `Accepted`, removing the message from the queue/subscription.
- When `not conn.ok`, returns `not result`
- Unchecked: `sends AMQP 1.0 Accepted disposition; covered by E2E and container suites`

### `sb_abandon(conn: ext/servicebus/session::SbConn, delivery_id: int) -> bool`
Settles Peek-Lock `delivery_id` as `Modified(delivery-failed=true)`, releasing its lock for
immediate redelivery.
- When `not conn.ok`, returns `not result`
- Unchecked: `sends AMQP 1.0 Modified disposition; covered by E2E and container suites`

### `sb_dead_letter(conn: ext/servicebus/session::SbConn, delivery_id: int, reason: bytes, description: bytes) -> bool`
Settles Peek-Lock `delivery_id` as `Rejected(com.microsoft:dead-letter)`, moving the message to
the entity's `$deadletterqueue`.
- When `not conn.ok`, returns `not result`
- Unchecked: `sends AMQP 1.0 Rejected dead-letter disposition; covered by E2E and container suites`

### `sb_receive_cel(conn: ext/servicebus/session::SbConn, entity_path: bytes, cel_expr: bytes, max_skip: int, abandon_skipped: bool, timeout_ms: int) -> SbMessage`
Receives Peek-Lock messages from `entity_path` until one whose JSON body satisfies
`ext/cel/eval::eval_json_bool(cel_expr, body) == 1`, settling skipped deliveries via `sb_abandon`
(when `abandon_skipped` is `true`) or `sb_complete`. Fails closed on invalid CEL.
- When `not conn.ok`, returns `not result.ok`
