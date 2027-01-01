# ext/nats/client

Pure-Terrane, Z3-verified **NATS Core + Headers + JetStream** client over dual-stack TCP and
RFC 8446 TLS 1.3 (supporting both NATS STARTTLS after `INFO` and direct TLS-first connections),
with automatic `PING`/`PONG` keepalives, inbox request/reply, `ext/cel/eval` JSON message
filtering, and JetStream stream/consumer/ack operations.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/json` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Core NATS + JetStream client over TCP or TLS 1.3 (`tls_first=true` for NATS 2.10+ handshake-first TLS). Prefer `nats_js_*` for durable streams and explicit acks, and `nats_next_msg_cel` for JSON payload filtering.

## Behavior

### `nats_config_default(host: bytes, port: int) -> NatsConfig`
Creates a cleartext NATS client config for `(host, port)` with default client name `"terrane"`
and 10s socket timeout.
- Returns `result.port == port and not result.use_tls`

### `nats_config_with_auth(cfg: NatsConfig, user: bytes, pass: bytes, auth_token: bytes) -> NatsConfig`
Returns a copy of `cfg` with username/password or bearer `auth_token` credentials attached.
- Returns `result.port == cfg.port and result.use_tls == cfg.use_tls`

### `nats_config_tls(host: bytes, port: int, tls_cfg: ext/tls/conn::TlsConfig, tls_first: bool) -> NatsConfig`
Creates a TLS 1.3 NATS config. When `tls_first` is `false` (standard NATS), performs STARTTLS
immediately after reading the server `INFO` line; when `true`, performs TLS before `INFO`.
- Returns `result.port == port and result.use_tls and result.tls_first == tls_first`

### `nats_connect(cfg: NatsConfig) -> NatsConn`
Connects to the NATS server, reads `INFO`, upgrades to TLS 1.3 if configured, sends `CONNECT`
and `PING`, and waits for `PONG`. Rejects invalid ports (`not 1..=65535`) fail-closed.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `nats_is_open(conn: NatsConn) -> bool`
Returns `true` iff `conn` is open.
- Returns `result == conn.ok`

### `nats_last_error(conn: NatsConn) -> bytes`
Returns the last error recorded on `conn`.
- Unchecked: `trivial field accessor on NatsConn`

### `nats_close(conn: NatsConn) -> unit`
Closes the underlying TCP or TLS 1.3 connection and marks `conn` closed.
- Returns `not conn.ok`
- Unchecked: `performs live TCP/TLS socket teardown`

### `nats_ping(conn: NatsConn) -> bool`
Sends `PING\r\n` and waits for `PONG\r\n`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS NATS roundtrip; covered by E2E and container suites`

### `nats_publish(conn: NatsConn, subject: bytes, payload: bytes) -> bool`
Publishes `payload` to `subject` via `PUB`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS NATS I/O; covered by E2E and container suites`

### `nats_publish_headers(conn: NatsConn, subject: bytes, reply_to: bytes, headers_kv: bytes, payload: bytes) -> bool`
Publishes `payload` with `NATS/1.0` headers (`Key: Value\n` lines) via `HPUB`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS NATS I/O; covered by E2E and container suites`

### `nats_subscribe(conn: NatsConn, subject: bytes, queue_group: bytes) -> int`
Subscribes to `subject` (with optional `queue_group`) and returns the allocated positive `sid`,
or `0` on failure.
- When `not conn.ok`, returns `result == 0`
- Unchecked: `performs live TCP/TLS NATS I/O; covered by E2E and container suites`

### `nats_unsubscribe(conn: NatsConn, sid: int, max_msgs: int) -> bool`
Sends `UNSUB <sid> [<max_msgs>]\r\n`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live TCP/TLS NATS I/O; covered by E2E and container suites`

### `nats_next_msg(conn: NatsConn) -> NatsMsg`
Reads the next `MSG` or `HMSG` delivery, automatically answering server `PING` keepalives.
- When `not conn.ok`, returns `not result.ok`

### `nats_next_msg_cel(conn: NatsConn, cel_expr: bytes, max_skip: int) -> NatsMsg`
Consumes deliveries until one whose JSON payload satisfies `ext/cel/eval::eval_json_bool(cel_expr, payload) == 1`
(skipping at most `max_skip` non-matching messages). Fails closed on invalid CEL expressions.
- When `not conn.ok`, returns `not result.ok`

### `nats_request(conn: NatsConn, subject: bytes, payload: bytes) -> NatsMsg`
Performs a synchronous inbox request/reply (`SUB _INBOX...`, `UNSUB sid 1`, `PUB subject inbox`,
then receives the reply message).
- When `not conn.ok`, returns `not result.ok`

### `nats_js_create_stream(conn: NatsConn, stream: bytes, subject_pattern: bytes) -> bool`
Creates or updates an in-memory JetStream stream capturing `subject_pattern`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live JetStream API request; covered by E2E and container suites`

### `nats_js_publish(conn: NatsConn, subject: bytes, payload: bytes) -> ext/nats/proto::NatsPubAck`
Publishes `payload` to JetStream `subject` and parses the server `PubAck` JSON (`stream`, `seq`).
- When `not conn.ok`, returns `not result.ok`

### `nats_js_create_pull_consumer(conn: NatsConn, stream: bytes, durable: bytes, filter_subject: bytes) -> bool`
Creates an explicit-ack durable JetStream pull consumer on `stream`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live JetStream API request; covered by E2E and container suites`

### `nats_js_pull_next(conn: NatsConn, stream: bytes, durable: bytes) -> NatsMsg`
Fetches the next message from durable JetStream pull consumer `durable` on `stream`
(returning `reply_to` set to the `$JS.ACK.*` subject for explicit acknowledgement).
- When `not conn.ok`, returns `not result.ok`

### `nats_js_ack(conn: NatsConn, msg: NatsMsg) -> bool`
Acknowledges a JetStream message by publishing `"+ACK"` to `msg.reply_to`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live JetStream +ACK publish; covered by E2E and container suites`
