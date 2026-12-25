# ext/amqp/client

Pure-Terrane, Z3-verified **AMQP 0-9-1** RabbitMQ client over dual-stack TCP (`5672`) and
RFC 8446 TLS 1.3 (`5671`). Implements `Connection.{Start,Tune,Open,Close}` with SASL `PLAIN`,
`Channel.Open`, `Confirm.Select` publisher confirms, `Exchange.Declare`, `Queue.{Declare,Bind}`,
`Basic.{Qos,Publish,Get,Consume,Ack,Nack}`, automatic heartbeat replies, and `ext/cel/eval`
JSON delivery filtering.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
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
- AMQP 0-9-1 / RabbitMQ client over TCP or TLS 1.3. Call `amqp_confirm_select` before publishing for broker durability guarantees, set `amqp_basic_qos` before `amqp_basic_consume`, and always `amqp_ack` or `amqp_nack` deliveries.

## Behavior

### `amqp_config_default(host: bytes, port: int, vhost: bytes, username: bytes, password: bytes) -> AmqpConfig`
Creates a cleartext TCP AMQP 0-9-1 configuration targeting `(host, port)` with 10s socket timeout.
- Returns `result.port == port and not result.use_tls`

### `amqp_config_tls(host: bytes, port: int, vhost: bytes, username: bytes, password: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> AmqpConfig`
Creates a direct TLS 1.3 (`amqps://`) AMQP 0-9-1 configuration.
- Returns `result.port == port and result.use_tls`

### `amqp_connect(cfg: AmqpConfig) -> AmqpConn`
Connects over TCP or TLS 1.3, completes the AMQP 0-9-1 `Connection.{Start,Tune,Open}` SASL PLAIN
handshake, and opens channel `1`. Rejects invalid ports (`not 1..=65535`) fail-closed.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `amqp_is_open(conn: AmqpConn) -> bool`
Returns `true` iff `conn` is open.
- Returns `result == conn.ok`

### `amqp_last_error(conn: AmqpConn) -> bytes`
Returns the last transport or AMQP protocol error recorded on `conn`.
- Unchecked: `trivial field accessor on AmqpConn`

### `amqp_close(conn: AmqpConn) -> unit`
Sends `Connection.Close` best-effort, closes the TCP/TLS socket, and marks `conn` closed.
- Returns `not conn.ok`
- Unchecked: `performs live TCP/TLS socket teardown`

### `amqp_confirm_select(conn: AmqpConn) -> bool`
Enables RabbitMQ Publisher Confirms (`Confirm.Select`) on channel `1`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP RPC; covered by E2E and container suites`

### `amqp_exchange_declare(conn: AmqpConn, exchange: bytes, ex_type: bytes, durable: bool) -> bool`
Declares an AMQP exchange (`"direct"`, `"topic"`, `"fanout"`, `"headers"`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP RPC; covered by E2E and container suites`

### `amqp_queue_declare(conn: AmqpConn, queue: bytes, durable: bool) -> bytes`
Declares an AMQP queue (passing `""` requests a server-named queue) and returns its name, or
`""` on failure.
- When `not conn.ok`, returns `len(result) == 0`
- Unchecked: `performs live AMQP RPC; covered by E2E and container suites`

### `amqp_queue_bind(conn: AmqpConn, queue: bytes, exchange: bytes, routing_key: bytes) -> bool`
Binds `queue` to `exchange` with `routing_key`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP RPC; covered by E2E and container suites`

### `amqp_basic_qos(conn: AmqpConn, prefetch_count: int) -> bool`
Configures per-channel `Basic.Qos` prefetch count.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP RPC; covered by E2E and container suites`

### `amqp_publish(conn: AmqpConn, exchange: bytes, routing_key: bytes, content_type: bytes, body: bytes) -> bool`
Publishes a message via `Basic.Publish` + Content-Header + Content-Body frames, waiting for
`Basic.Ack` when publisher confirms are enabled.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP publish; covered by E2E and container suites`

### `amqp_basic_get(conn: AmqpConn, queue: bytes, no_ack: bool) -> AmqpDelivery`
Performs a synchronous `Basic.Get` pull from `queue` (returning `ok=false, error_msg="empty"`
when the queue is empty).
- When `not conn.ok`, returns `not result.ok`

### `amqp_basic_consume(conn: AmqpConn, queue: bytes, consumer_tag: bytes, no_ack: bool) -> bool`
Starts a push consumer (`Basic.Consume`) on `queue`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP consume; covered by E2E and container suites`

### `amqp_consume_next(conn: AmqpConn) -> AmqpDelivery`
Receives the next pushed `Basic.Deliver` + Content-Header + Content-Body message on channel `1`.
- When `not conn.ok`, returns `not result.ok`

### `amqp_consume_next_cel(conn: AmqpConn, cel_expr: bytes, max_skip: int, requeue_skipped: bool) -> AmqpDelivery`
Consumes pushed messages until one whose JSON body satisfies `ext/cel/eval::eval_json_bool(cel_expr, body) == 1`,
nacking skipped deliveries with `requeue = requeue_skipped`. Fails closed on invalid CEL.
- When `not conn.ok`, returns `not result.ok`

### `amqp_ack(conn: AmqpConn, delivery_tag: int) -> bool`
Acknowledges `delivery_tag` (`Basic.Ack`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP ack; covered by E2E and container suites`

### `amqp_nack(conn: AmqpConn, delivery_tag: int, requeue: bool) -> bool`
Negatively acknowledges `delivery_tag` (`Basic.Nack`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP nack; covered by E2E and container suites`
