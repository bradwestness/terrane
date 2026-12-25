# ext/redis/client

Native **RESP3 / RESP2** Redis client over dual-stack TCP and pure-Terrane TLS 1.3 (`ext/tls`),
supporting `HELLO 3` / `AUTH` / `SELECT` handshake, KV/hash/list/TTL commands, single-write
pipelining (`RedisPipeline`), and Pub/Sub (`SUBSCRIBE` / `PUBLISH` / `redis_next_message`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Native RESP3/RESP2 client over TCP or TLS 1.3 (`redis_config_tls`). Batch multi-command round trips with `pipe_new` / `pipe_exec`, and prefer `ext/redis/pool` (`redis_pool_with_conn`, `redis_rate_limit_allow`) in concurrent services.

## Behavior

### `redis_config_default(host: bytes, port: int) -> RedisConfig`

Creates a cleartext TCP `RedisConfig` targeting `(host, port)` with `hello_resp3 = true` and
`timeout_ms = 5000`.

### `redis_config_tls(host: bytes, port: int, tls_cfg: ext/tls/conn::TlsConfig) -> RedisConfig`

Creates a TLS 1.3 `RedisConfig` (`rediss://`) using `tls_cfg`.

### `redis_config_with_auth(cfg: RedisConfig, username: bytes, password: bytes, db_index: int) -> RedisConfig`

Returns a copy of `cfg` configured with ACL `username` (empty for `"default"`), `password`, and
logical database index `db_index` (`>= 0`).

### `redis_connect(cfg: RedisConfig) -> RedisConn`

Connects over TCP or TLS 1.3, negotiates `HELLO 3 [AUTH user pass]` (falling back to `AUTH` +
RESP2 if `HELLO` is rejected), and runs `SELECT <db_index>` when `db_index > 0`.

### `redis_is_open(conn: RedisConn) -> bool`

Returns `true` iff `conn` is open and healthy.

### `redis_close(conn: RedisConn) -> unit`

Closes `conn` (sending TLS `close_notify` when encrypted) and marks it closed.

### `redis_exec_raw(conn: RedisConn, encoded_cmd: bytes) -> ext/redis/resp::RespVal`

Writes a pre-encoded RESP command frame and reads one complete RESP2/RESP3 response frame.

### `redis_ping(conn: RedisConn) -> bool`

Sends `PING` and returns `true` iff the server responds with `PONG`.

### `redis_get(conn: RedisConn, key: bytes) -> ext/redis/resp::RespVal`

Executes `GET key` and returns the RESP response (`RESP_BULK` or `RESP_NULL`).

### `redis_set(conn: RedisConn, key: bytes, val: bytes) -> bool`

Executes `SET key val` and returns `true` on `OK`.

### `redis_set_ex(conn: RedisConn, key: bytes, val: bytes, ttl_secs: int) -> bool`

Executes `SET key val EX ttl_secs` and returns `true` on `OK`.

### `redis_del(conn: RedisConn, key: bytes) -> int`

Executes `DEL key` and returns the number of deleted keys (`>= 0`), or `-1` on error.

### `redis_incr(conn: RedisConn, key: bytes) -> int`

Executes `INCR key` and returns the incremented integer value, or `-1` on error.

### `redis_incr_by(conn: RedisConn, key: bytes, delta: int) -> int`

Executes `INCRBY key delta` and returns the updated integer value, or `-1` on error.

### `redis_expire(conn: RedisConn, key: bytes, ttl_secs: int) -> bool`

Executes `EXPIRE key ttl_secs` and returns `true` iff the timeout was set.

### `redis_ttl(conn: RedisConn, key: bytes) -> int`

Executes `TTL key` and returns remaining TTL in seconds (`-1` no expiry, `-2` missing key).

### `redis_hset(conn: RedisConn, key: bytes, field_name: bytes, val: bytes) -> int`

Executes `HSET key field_name val` and returns the number of newly created fields (`>= 0`), or `-1` on error.

### `redis_hget(conn: RedisConn, key: bytes, field_name: bytes) -> ext/redis/resp::RespVal`

Executes `HGET key field_name` and returns the RESP value.

### `redis_lpush(conn: RedisConn, key: bytes, val: bytes) -> int`

Executes `LPUSH key val` and returns the resulting list length (`>= 0`), or `-1` on error.

### `redis_rpop(conn: RedisConn, key: bytes) -> ext/redis/resp::RespVal`

Executes `RPOP key` and returns the popped RESP value (`RESP_BULK` or `RESP_NULL`).

### `pipe_new() -> RedisPipeline`

Creates an empty request pipeline buffer.

### `pipe_push_raw(p: RedisPipeline, encoded_cmd: bytes) -> unit`

Appends a pre-encoded RESP command onto pipeline `p`.

### `pipe_set(p: RedisPipeline, key: bytes, val: bytes) -> unit`

Queues `SET key val` onto pipeline `p`.

### `pipe_get(p: RedisPipeline, key: bytes) -> unit`

Queues `GET key` onto pipeline `p`.

### `pipe_incr(p: RedisPipeline, key: bytes) -> unit`

Queues `INCR key` onto pipeline `p`.

### `pipe_exec(conn: RedisConn, p: RedisPipeline) -> ext/redis/resp::RespVal`

Writes all queued commands in `p` in a single socket write and reads all `p.count` replies back
packed into a synthetic `RESP_ARRAY` frame accessible via `ext/redis/resp::array_item`.

### `redis_publish(conn: RedisConn, channel: bytes, msg: bytes) -> int`

Executes `PUBLISH channel msg` and returns the number of receiving subscribers (`>= 0`), or `-1` on error.

### `redis_subscribe(conn: RedisConn, channel: bytes) -> bool`

Executes `SUBSCRIBE channel` and consumes the initial subscription acknowledgement frame.

### `redis_unsubscribe(conn: RedisConn, channel: bytes) -> bool`

Executes `UNSUBSCRIBE channel` and consumes the acknowledgement frame.

### `redis_next_message(conn: RedisConn) -> ext/redis/resp::RespVal`

Reads the next Pub/Sub push/array frame (`["message", channel, payload]`) from `conn`.
