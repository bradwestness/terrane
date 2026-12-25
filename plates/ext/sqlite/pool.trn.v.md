# ext/sqlite/pool

Single-writer + bounded read-only reader pool (`SqlitePool`) for single-node production SQLite
applications. Opens one WAL-configured read-write connection (`writer`) plus `1..=4` read-only
reader handles (`r0..r3`) and exposes closure-driven `with_write` and `with_read` helpers.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Allocate `pool_open(dir, filename, reader_count, 5000)` once outside `(arena_scope ...)` for concurrent WAL apps (1 serialized writer via `pool_with_write`, N parallel readers via `pool_with_read`).

## Behavior

### `pool_open(dir: bytes, filename: bytes, reader_count: int, busy_timeout_ms: int) -> SqlitePool`

Opens a WAL-mode single-writer SQLite connection plus `clamp(reader_count, 1, 4)` read-only reader
handles over `filename` inside sandboxed directory `dir`.

### `pool_is_open(pool: SqlitePool) -> bool`

Returns `true` iff the writer connection and all requested reader connections are open.

### `pool_reader_count(pool: SqlitePool) -> int`

Returns the number of active read-only reader connections (`0..=4`).

### `pool_with_write(pool: SqlitePool, body: ext/sqlite/db::TxFn) -> int`

Runs closure `body` inside an atomic SQLite transaction (`BEGIN` -> `body(writer)` -> `COMMIT` /
`ROLLBACK`) on the single writer connection.

### `pool_with_read(pool: SqlitePool, body: ReadFn) -> int`

Dispatches closure `body(reader)` to the next read-only reader handle in round-robin order.

### `pool_close(pool: SqlitePool) -> bool`

Closes the writer and all read-only reader connections cleanly.
