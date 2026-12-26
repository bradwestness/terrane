# SQL Databases & Local Storage

Terrane includes pure-Terrane wire-protocol SQL drivers for **PostgreSQL**, **MySQL / MariaDB**, **Microsoft SQL Server (TDS 8.0)**, and **libSQL / Turso**, an embedded zero-dependency **SQLite 3.55.0** engine (`sqlite3.wasm` AOT-compiled into your binary), a dialect-neutral SQL parameter/placeholder codec (`ext/sql/driver`), and crash-safe local storage (`ext/storage`).

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Plate / Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/sql/driver` | `alloc` | Dialect-neutral placeholder rewriter (`$1` / `?` / `@p1`), identifier quoting, read-only guard, and typed TLV parameter builder shared by `ext/cel/sql`, `terrane gen`, and every SQL driver |
| `ext/postgres/{client,pool,migrate,scram,wire}` | `alloc, clock, fs, net, rng` | Native PostgreSQL v3.0 driver: TLS 1.3 STARTTLS, `SCRAM-SHA-256`, prepared statement cache, pipelined Extended Query, non-blocking I/O, `pg_with_tx`, pooling, and SHA-256 migrations |
| `ext/mysql/{client,auth,wire}` | `alloc, clock, fs, net, rng` | Native MySQL / MariaDB driver: TLS 1.3, `caching_sha2_password` & `mysql_native_password`, prepared binary-protocol queries (`mysql_query_params`), and `mysql_with_tx` |
| `ext/mssql/{client,tds,utf16}` | `alloc, clock, fs, net, rng` | Native SQL Server & Azure SQL driver: TDS 8.0 strict TLS, `FEDAUTH` (Azure Entra WLI bearer tokens), `sp_executesql` parameterized RPCs, and `mssql_with_tx` |
| `ext/sqlite/{db,pool,migrate}` | `alloc, io, fs` | Embedded SQLite 3.55.0 (`sqlite3.wasm` AOT-compiled, zero `.so`/`.dll` deps): prepared queries, JSON export, `with_tx`, WAL + reader/writer pool, and SHA-256 migrations |
| `ext/libsql/{client,hrana}` | `alloc, clock, fs, http, net, rng` | Turso / libSQL Hrana-over-HTTP/TLS client with parameterized pipelines and CEL queries (`libsql_query_cel`) |
| `ext/storage/{cache,wal_kv}` | `alloc, clock, fs` | Durable TTL key-value cache with stale-on-error fallback (`cache`) and 4 KB-aligned Castagnoli CRC-32C append-only WAL KV store with torn-tail recovery (`wal_kv`) |

*(Need DuckDB, LMDB, RocksDB, ODBC, Oracle OCI, or system `libsqlite3`? See [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]].)*

---

## 1. Unified Parameter TLV & `terrane gen` (`ext/sql/driver`)

All SQL drivers accept the compact typed TLV parameter buffer built by `ext/sql/driver` (and emitted automatically by `ext/cel/sql::compile_where` and `terrane gen --from sql`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/sql/driver as sqld)

(let p0 (call sqld::params_new))
(let p1 (call sqld::params_push_text p0 "open"))
(let p2 (call sqld::params_push_int p1 50))
; Pass `p2` directly to pg_query_tlv, mysql_query_params, mssql_query_params, sqlite::query_json_tlv, or libsql_query_params
```

</details>

---

## 2. PostgreSQL (`ext/postgres`)

Native v3.0 wire protocol over TCP or pure-Terrane TLS 1.3 (`SSLRequest` STARTTLS) with `SCRAM-SHA-256` authentication, automatic prepared-statement caching, pipelining, connection pooling, and checksummed schema migrations.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/postgres/client as pg)
(use ext/postgres/wire as pgw)
(use ext/postgres/pool as pgp)
(use ext/postgres/migrate as pgm)
(use ext/tls/conn as tls)

; Connect with TLS 1.3 (ssl_mode: 0=disable, 1=prefer, 2=require/verify)
(let cfg0 (call pg::pg_config_default "db.internal" 5432 "app" password "prod"))
(let cfg  (call pg::pg_config_with_ssl cfg0 2 (call tls::tls_config_default)))

; Run checksummed migrations on a single connection
(let c (call pg::pg_connect cfg))
(do (call pgm::pg_ensure_migrations_table c))
(let _m (call pgm::pg_apply_migration c 1 "create_orders"
          "CREATE TABLE IF NOT EXISTS orders (id BIGSERIAL PRIMARY KEY, status TEXT NOT NULL, total BIGINT NOT NULL)"))

; Parameterized cached prepared query
(let p (call pgw::pg_params_new))
(do (call pgw::pg_param_text p "paid"))
(let res (call pg::pg_query_cached c "SELECT id, total FROM orders WHERE status = $1 ORDER BY id" p))
(let json_rows (call pg::pg_result_to_json res))
(do (call pg::pg_close c))

; Bounded connection pool + atomic transaction closure
(let pool (call pgp::pg_pool_new cfg 8))
(let rc (call pgp::pg_pool_with_tx pool tx_closure))
(do (call pgp::pg_pool_close pool))
```

</details>

### Pipelining & Zero-Allocation Multiplexing for High Throughput

Batch multiple statements into a single network round trip with `pg_pipeline_begin` -> `pg_pipeline_add_prepared` (N times) -> `pg_pipeline_flush` -> `pg_pipeline_next` (N times), or multiplex non-blocking pipelines directly onto `ext/http/server::ConnPool` (`pool_watch_fd` + `PendingQueue` + `pool_write_slot_response`) via `pg_set_nonblock`, `pg_fd`, `pg_pipeline_send_nb`, `pg_poll_read_nb`, and zero-allocation `pg_try_next_rows` / `pg_conn_rows_buf` (with `pg_params_reset` + `pg_param_int` for flat RSS under continuous load).

---

## 3. MySQL & MariaDB (`ext/mysql`)

Native MySQL 8+ / MariaDB client with TLS 1.3, `caching_sha2_password` + `mysql_native_password`, binary-protocol prepared statements (`COM_STMT_PREPARE` / `COM_STMT_EXECUTE`), and closure-scoped transactions.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/mysql/client as my)
(use ext/sql/driver as sqld)
(use ext/tls/conn as tls)

(let cfg (call my::mysql_config_tls "127.0.0.1" 3306 "shop" "app" password (call tls::tls_config_default)))
(let conn (call my::mysql_connect cfg))
(let p (call sqld::params_push_int (call sqld::params_new) 100))
(let res (call my::mysql_query_params conn "SELECT id, name FROM items WHERE price >= ?" p))
(let nrows (call my::mysql_row_count res))
(let first_name (call my::mysql_cell_text res 0 1))
(do (call my::mysql_close conn))
```

</details>

---

## 4. Microsoft SQL Server & Azure SQL (`ext/mssql`)

Speaks **TDS 8.0** (strict TLS 1.3 before `PRELOGIN`) or standard TDS 7.4, supports passwordless **Azure Entra `FEDAUTH`** (paired with `ext/auth/entra`), and executes parameterized queries via `sp_executesql` RPC frames.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/mssql/client as ms)
(use ext/auth/entra as entra)
(use ext/sql/driver as sqld)
(use ext/tls/conn as tls)

; Passwordless Azure SQL via Workload Identity / Managed Identity
(let tok (call entra::entra_acquire_token (call entra::entra_config_from_env) (call entra::entra_scope_sql)))
(let cfg0 (call ms::mssql_config_tls8 "myserver.database.windows.net" 1433 "appdb" "" "" (call tls::tls_config_default)))
(let cfg  (call ms::mssql_config_with_fedauth cfg0 (get tok access_token)))

(let conn (call ms::mssql_connect cfg))
(let p (call sqld::params_push_text (call sqld::params_new) "active"))
(let res (call ms::mssql_query_params conn "SELECT id, email FROM users WHERE status = @p1" p))
(let id0 (call ms::mssql_cell_i64 res 0 0))
(do (call ms::mssql_close conn))
```

</details>

---

## 5. Embedded SQLite 3.55.0 (`ext/sqlite`)

`ext/sqlite` AOT-compiles `sqlite3.wasm` directly into your native binary (zero system `libsqlite3.so` required) and stays strictly confined to `Only: alloc, io, fs`.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/sqlite/db as db)
(use ext/sqlite/migrate as mig)
(use ext/sqlite/pool as sp)

; Open file-backed DB (or db::open_memory for tests), enable WAL + busy_timeout, apply migrations
(let conn (call db::open_file "./data" "app.db"))
(do (call mig::configure_production conn 5000))
(do (call mig::ensure_migrations_table conn))
(let _v (call mig::apply_migration conn 1 "init"
          "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY AUTOINCREMENT, body TEXT NOT NULL)"))

; Parameterized writes & JSON query output
(do (call db::exec_one_text conn "INSERT INTO notes (body) VALUES (?)" "ship docs"))
(let rows_json (call db::query_all_json conn "SELECT id, body FROM notes ORDER BY id DESC"))
(do (call db::close conn))

; Or use SqlitePool (1 writer + N read-only readers under WAL)
(let pool (call sp::pool_open "./data" "app.db" 4 5000))
(let rc (call sp::pool_with_write pool write_closure))
(do (call sp::pool_close pool))
```

</details>

*(Because `runtime/wasm_aot` allocates linear memory and fd slabs on the OS heap, `ext/sqlite` calls are 100% safe inside `ext/http/app`'s per-request `(arena_scope ...)`.)*

---

## 6. libSQL / Turso (`ext/libsql`)

Connect to Turso Cloud or self-hosted `sqld` over Hrana HTTP/TLS with parameterized pipelines and schema-checked CEL queries:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/libsql/client as lsql)

(let cfg (call lsql::libsql_config_default "https://my-db.turso.io" auth_token))
(let res (call lsql::libsql_query_cel cfg "events" "id,kind,score" "id:int,kind:str,score:int"
           "kind == 'signup' && score >= 80" "id DESC" 25))
```

</details>

---

## 7. Durable Local Cache & Crash-Safe WAL KV (`ext/storage`)

When you want local persistence without SQL overhead:

- **`ext/storage/cache`** — TTL-bounded key-value cache with stale-on-error fallback (used in [`examples/weather/`](https://github.com/bradwestness/terrane/tree/main/examples/weather) so dashboards still render if upstream APIs time out):
  <details>
  <summary>Under the hood: agent-synthesized <code>.trn</code></summary>

  ```lisp
  (use ext/storage/cache as cache)
  (let hit (call cache::cache_get "weather.tkv" "forecast:msp" 600))
  ; Inspect (get hit found), (get hit stale), (get hit value); refresh via cache_put
  ```

  </details>
- **`ext/storage/wal_kv`** — 4 KB-aligned append-only WAL with Castagnoli CRC-32C checksums and automatic torn-tail recovery:
  <details>
  <summary>Under the hood: agent-synthesized <code>.trn</code></summary>

  ```lisp
  (use ext/storage/wal_kv as wal)
  (do (call wal::wal_kv_put "state.wal" "cursor" "4201"))
  (let v (call wal::wal_kv_get "state.wal" "cursor"))
  ```

  </details>

---

**Prev:** [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[NoSQL, Analytics, Search & Object Storage|Ext-NoSQL-Analytics-Search-and-S3]]
