# ext/postgres/pool

Bounded PostgreSQL connection pool (`PgPool`, up to 4 reusable TCP/TLS connections with lazy
reconnect and automatic eviction of broken or dirty-transaction sockets), exposing closure-driven
`pg_pool_with_conn` and `pg_pool_with_tx`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Allocate `pg_pool_new(cfg, max_conns)` once outside `(arena_scope ...)` and run scoped work via `pg_pool_with_conn` or `pg_pool_with_tx` so connections are always returned cleanly.

## Behavior

### `pg_pool_new(cfg: ext/postgres/client::PgConfig, max_conns: int) -> PgPool`

Creates a lazy PostgreSQL connection pool bounded to `clamp(max_conns, 1, 4)` reusable connections.

### `pg_pool_with_conn(pool: PgPool, body: ext/postgres/client::PgTxFn) -> int`

Acquires the next healthy idle connection in round-robin order (reconnecting transparently if
closed or in a dirty transaction state `tx_status != 'I'`), executes `body(conn)`, and returns its
result code (or `-1` if connect fails).

### `pg_pool_with_tx(pool: PgPool, body: ext/postgres/client::PgTxFn) -> int`

Acquires a pooled connection and runs `body(conn)` inside `ext/postgres/client::pg_with_tx`.

### `pg_pool_close(pool: PgPool) -> unit`

Terminates and closes all open pooled connections cleanly.
