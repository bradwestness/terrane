# ext/mongo/client

Pure-Terrane, Z3-verified MongoDB wire protocol client over dual-stack TCP (`std/net/tcp`)
and pure-Terrane TLS 1.3 (`ext/tls`). Supports `hello` handshake with Zstd `OP_COMPRESSED`
negotiation (`std/compress/zstd`), RFC 5802 / RFC 7677 `SCRAM-SHA-256` authentication
(`saslStart` / `saslContinue` with constant-time server-signature verification), arbitrary
command execution (`mongo_run_cmd`), `mongo_ping`, `mongo_insert_one`, `mongo_find`, and
CEL-powered `mongo_find_cel` / `mongo_update_one_cel` / `mongo_delete_one_cel`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/cel` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Guidance
- Native MongoDB `OP_MSG` client with TLS 1.3, SCRAM-SHA-256, and Zstd (`mongo_config_with_zstd`). Prefer `mongo_find_cel`, `mongo_update_one_cel`, and `mongo_delete_one_cel` for concise CEL-to-BSON filtering.

## Behavior

### `mongo_config_default(host: bytes, port: int) -> MongoConfig`
Creates a cleartext TCP `MongoConfig` targeting `(host, port)` with `auth_db = "admin"` and
`timeout_ms = 5000`.
- Returns `result.port == port and not result.use_tls and not result.use_zstd`

### `mongo_config_tls(host: bytes, port: int, tls_cfg: ext/tls/conn::TlsConfig) -> MongoConfig`
Creates a TLS 1.3 `MongoConfig` targeting `(host, port)` using `tls_cfg`.
- Returns `result.port == port and result.use_tls`

### `mongo_config_with_auth(cfg: MongoConfig, auth_db: bytes, username: bytes, password: bytes) -> MongoConfig`
Returns a copy of `cfg` configured for `SCRAM-SHA-256` authentication against `auth_db`.
- Returns `len(result.username) == len(username)`

### `mongo_config_with_zstd(cfg: MongoConfig, enable: bool) -> MongoConfig`
Returns a copy of `cfg` with `OP_COMPRESSED` Zstd wire compression enabled or disabled.
- Returns `result.use_zstd == enable`

### `mongo_connect(cfg: MongoConfig) -> MongoConn`
Connects over TCP or TLS 1.3, runs `hello` (negotiating Zstd compression when requested), and
completes `SCRAM-SHA-256` authentication (`saslStart` + `saslContinue`) when `cfg.username` is
non-empty. Fails closed on invalid ports, handshake failures, or SCRAM verification errors.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `mongo_is_open(conn: MongoConn) -> bool`
Returns `true` iff `conn` is open and healthy.
- Returns `result == conn.ok`

### `mongo_zstd_active(conn: MongoConn) -> bool`
Returns `true` iff `OP_COMPRESSED` Zstd wire compression was negotiated with the server.
- Returns `result == conn.use_zstd`

### `mongo_last_error(conn: MongoConn) -> bytes`
Returns the last transport or MongoDB command error message recorded on `conn`.
- Unchecked: `trivial field accessor on MongoConn; covered by E2E Suite #92`

### `mongo_close(conn: MongoConn) -> unit`
Closes `conn` (sending TLS `close_notify` when encrypted) and marks it closed.
- Unchecked: `performs live TCP/TLS socket teardown; covered by E2E Suite #92`

### `mongo_run_cmd(conn: MongoConn, db: bytes, cmd_body: bytes) -> MongoCmdResult`
Appends `"$db": db` to BSON body `cmd_body`, sends it over `OP_COMPRESSED(ZSTD)` (when active)
or `OP_MSG`, and validates `ok == 1` on the reply document.
- When `not conn.ok`, returns `not result.ok`

### `mongo_ping(conn: MongoConn) -> bool`
Sends `{ "ping": 1, "$db": "admin" }` and returns `true` iff the server replies `ok: 1`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live ping OP_MSG RPC over net effect; covered by E2E Suite #92`

### `mongo_insert_one(conn: MongoConn, db: bytes, coll: bytes, doc_bytes: bytes) -> MongoCmdResult`
Inserts a single BSON document `doc_bytes` into `db.coll` via the `insert` command, setting
`result.count` to the inserted document count `n`.
- When `not conn.ok`, returns `not result.ok`

### `mongo_find(conn: MongoConn, db: bytes, coll: bytes, filter_doc: bytes, limit: int) -> MongoCmdResult`
Runs `find` on `db.coll` with BSON `filter_doc` and optional positive `limit`, extracting
`cursor.firstBatch` into `result.batch` and its length into `result.count`.
- When `not conn.ok`, returns `not result.ok`

### `mongo_find_cel(conn: MongoConn, db: bytes, coll: bytes, cel_expr: bytes, limit: int) -> MongoCmdResult`
Compiles CEL predicate `cel_expr` via `ext/mongo/cel::mongo_compile_cel` into a safe BSON
filter document and executes `mongo_find`, failing closed on syntax or operator-injection errors.
- When `not conn.ok`, returns `not result.ok`

### `mongo_update_one_cel(conn: MongoConn, db: bytes, coll: bytes, cel_expr: bytes, set_doc: bytes) -> MongoCmdResult`
Compiles `cel_expr` into a safe BSON filter document and runs `update` (`$set: set_doc`,
`multi: false`) on `db.coll`, returning `nModified` in `result.count`.
- When `not conn.ok`, returns `not result.ok`

### `mongo_delete_one_cel(conn: MongoConn, db: bytes, coll: bytes, cel_expr: bytes) -> MongoCmdResult`
Compiles `cel_expr` into a safe BSON filter document and runs `delete` (`limit: 1`) on `db.coll`,
returning deleted count `n` in `result.count`.
- When `not conn.ok`, returns `not result.ok`
