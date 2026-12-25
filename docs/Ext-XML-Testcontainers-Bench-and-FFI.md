# XML, Testcontainers, Benchmarking & Native FFI

This guide covers Terrane's specialized extension libraries for **XPath/XQuery/XSLT** (`ext/xml`), **ephemeral container integration testing** (`ext/testcontainers`), **latency histograms & HTTP load testing** (`ext/bench`), and **capability-gated native C-ABI / OS / enterprise FFI bindings** (`plates/ffi/*`).

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Plate / Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/xml/{xquery,xslt}` | `alloc` | Pure-Terrane XPath/XQuery evaluator and XSLT 1.0 stylesheet processor over `std/xml` |
| `ext/testcontainers/{spec,runtime,presets}` | `alloc, clock, fs, io, net, proc, rng` (`spec`/`presets`: `alloc`) | Auto-detecting Docker/Podman container runner with TCP/log/exec readiness probes and 15 built-in datastore/broker presets |
| `ext/bench/{stats,runner,http}` | `alloc, async, clock, fs, io, net` (`stats`: `alloc`, `runner`: `alloc, clock, io`) | 64-bucket microsecond/millisecond latency histograms (`p50`/`p95`/`p99`), microbenchmark JSON reports, and multi-threaded HTTP/1.1 keep-alive/pipelining load generator |
| `plates/ffi/*` (14 modules) | `alloc, ffi` | Explicit capability-gated (`Only: ffi`) C-ABI bindings: `cabi`, embedded/enterprise DBs (`duckdb`, `lmdb`, `rocksdb`, `sqlite`, `odbc`, `oracle`), Kerberos/SPNEGO (`krb5`), OS keyring (`keychain`), and native desktop (`webview`, `tray`, `dialog`, `notify`, `telemetry`) |

---

## 1. XPath, XQuery & XSLT (`ext/xml`)

Built strictly on `Only: alloc` over `std/xml` — safe to run inside untrusted-input parsers or browser Wasm:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/xml/xquery as xq)
(use ext/xml/xslt as xslt)

; Validate & evaluate XPath / XQuery expressions
(if (call xq::xquery_validate "//item[@active='true']/name/text()")
  (then
    (let matches (call xq::xquery_eval xml_doc "//item[@active='true']/name/text()"))
    ...))

; Validate & execute an XSLT 1.0 stylesheet transform
(if (call xslt::xslt_validate stylesheet_xml)
  (then
    (let html_out (call xslt::xslt_transform xml_doc stylesheet_xml))
    ...))
```

</details>

---

## 2. Ephemeral Integration Testing (`ext/testcontainers`)

`ext/testcontainers` discovers `podman` or `docker` automatically (`tc_detect_cli`), maps ephemeral host ports, waits for TCP/log/exec readiness, and guarantees container cleanup via `tc_with_container`.

### 15 Built-In Presets (`ext/testcontainers/presets`)

| Preset | Service |
| :--- | :--- |
| `tc_postgres_spec(password, db)` | PostgreSQL |
| `tc_mysql_spec(root_password, db)` | MySQL |
| `tc_mssql_spec(sa_password)` | Microsoft SQL Server |
| `tc_libsql_spec()` | libSQL / `sqld` |
| `tc_redis_spec()` | Redis / Valkey |
| `tc_mongo_spec(username, password)` | MongoDB |
| `tc_cassandra_spec()` | Apache Cassandra |
| `tc_clickhouse_spec(password, db)` | ClickHouse |
| `tc_dynamodb_spec()` | DynamoDB Local |
| `tc_influxdb_spec(org, bucket, token)` | InfluxDB |
| `tc_qdrant_spec()` | Qdrant |
| `tc_s3_spec(access_key, secret_key)` | MinIO (S3-compatible) |
| `tc_kafka_spec()` | Apache Kafka / Redpanda |
| `tc_nats_spec()` | NATS + JetStream |
| `tc_rabbitmq_spec(user, password)` | RabbitMQ (AMQP 0-9-1) |

### Usage Example

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/testcontainers/presets as tcp)
(use ext/testcontainers/runtime as tcr)
(use ext/postgres/client as pg)

(fn run_pg_test
  (params (ref c tcr::Container))
  (eff alloc clock fs io net proc rng)
  (ret i64)
  (body
    (let cfg (call pg::pg_config_default (get c host) (get c host_port) "postgres" "secret" "appdb"))
    (let conn (call pg::pg_connect cfg))
    (let ok (call pg::pg_is_open conn))
    (do (call pg::pg_close conn))
    (ret (select ok 0 1))))

; Starts container, waits until ready, runs callback, and always removes container on exit
(let spec (call tcp::tc_postgres_spec "secret" "appdb"))
(let rc (call tcr::tc_with_container spec (closure tcr::ContainerTestFn run_pg_test)))
```

</details>

Customize any image with `tc_spec_new`, `tc_spec_with_env`, `tc_spec_with_arg`, `tc_spec_with_wait_tcp`, `tc_spec_with_wait_log`, `tc_spec_with_wait_exec`, and `tc_spec_with_label`.

---

## 3. Microbenchmarks & HTTP Load Generator (`ext/bench`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/bench/runner as br)
(use ext/bench/http as bh)
(use ext/bench/stats as bs)

; Microbenchmark timer -> JSON report
(let t (call br::timer_start "json_parse"))
; ... run 10000 iterations ...
(let rep (call br::timer_finish t 10000))
(do (call br::print_report_json rep))

; Multi-threaded HTTP/1.1 keep-alive + pipelining load generator
; (host, port, path, threads=4, conns=64, pipeline=8, duration_ms=5000)
(let cfg (call bh::http_bench_config "127.0.0.1" 8080 "/json" 4 64 8 5000))
(let summary (call bh::run_http_bench cfg))
(let json_out (call bs::format_http_summary_json "/json" 4 64 8 summary))
```

</details>

---

## 4. Capability-Gated Native C-ABI & OS Bindings (`plates/ffi/`)

When you need to call into an existing C shared library, an enterprise database client, OS keychains, or native desktop UI, Terrane isolates every foreign call behind an explicit **`ffi`** capability (`Only: alloc, ffi`). Modules without `ffi` in their `_plate.trn.v.md` can never load shared libraries or touch raw pointers.

| Module | What It Binds (Cross-Platform Dynamic Loading) |
| :--- | :--- |
| `ffi/cabi` | Low-level `dlopen`/`LoadLibrary` (`ffi_open`, `ffi_open_any`, `ffi_sym`, `ffi_close`), `ffi_call0..8` / `ffi_call_many` / `ffi_call_f64_*`, and raw pointer read/write helpers |
| `ffi/duckdb` | Embedded **DuckDB** (`libduckdb`) with SQL queries, typed column reads, and `duckdb_query_cel` |
| `ffi/lmdb` | Memory-mapped **LMDB** (`liblmdb`) ACID key-value transactions (`lmdb_open`, `lmdb_put`/`get`/`del`, `lmdb_txn_*`) |
| `ffi/rocksdb` | Embedded **RocksDB** (`librocksdb`) LSM key-value store (`rocksdb_open`, `put`/`get`/`delete`) |
| `ffi/sqlite` | System `libsqlite3` (alternative to zero-dependency `ext/sqlite` when system extensions are required), with `sys_sqlite_prepare_cel` |
| `ffi/odbc` | **ODBC** (`libodbc` / `odbc32.dll` / `libiodbc`) for DB2, Snowflake, SAP HANA, Informix, and legacy enterprise RDBMS (`odbc_query_cel`) |
| `ffi/oracle` | **Oracle Database** via ODPI-C / OCI (`oracle_connect`, `oracle_prepare`, `oracle_bind_*`, `oracle_query_cel`, `oracle_commit`) |
| `ffi/krb5` | **Kerberos / SPNEGO / GSSAPI / SSPI** (`libgssapi_krb5` / `Secur32.dll`) single-sign-on token stepping (`krb5_build_spn`, `krb5_step`) |
| `ffi/keychain` | OS credential stores: macOS Keychain (`Security.framework`), Windows DPAPI / Credential Manager (`keychain_dpapi_protect`), Linux Secret Service (`libsecret`) |
| `ffi/webview` | Native OS WebView windows (`WebKitGTK`, macOS `WKWebView`, Windows `WebView2`) |
| `ffi/tray` | Native system tray / macOS menu bar status icons (`tray_open`, `tray_show`, `tray_set_tooltip`) |
| `ffi/dialog` | Native OS open/save file dialogs and alert boxes (`dialog_open_file`, `dialog_save_file`, `dialog_alert`) |
| `ffi/notify` | Native OS desktop notifications (`notify_open`, `notify_send`) |
| `ffi/telemetry` | Native host CPU, RAM, GPU, and thermal telemetry sampling (`telemetry_sample`) |

### Spec & Usage Example (`ffi/duckdb`)

```markdown
## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi` (allow: `alloc, ffi`)
```

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ffi/duckdb as duck)

(let db (call duck::duckdb_open ":memory:"))
(if (call duck::duckdb_is_open db)
  (then
    (let _c (call duck::duckdb_exec db "CREATE TABLE sales (region VARCHAR, amt BIGINT); INSERT INTO sales VALUES ('us', 120), ('eu', 80);"))
    (let res (call duck::duckdb_query_cel db "sales" "region,amt" "amt >= 100" "region:str,amt:int"))
    (let n (call duck::duckdb_row_count db res))
    (let top_region (call duck::duckdb_val_text db res 0 0))
    (do (call duck::duckdb_destroy_result db res))
    (do (call duck::duckdb_close db))))
```

</details>

Every `ffi/*` module also provides an explicit `*_open_lib(lib_path, ...)` constructor alongside auto-discovery `*_open(...)`, making custom library paths and hermetic testing straightforward.

---

**Prev:** [[Host, Config, CLI, Observability & Resilience|Ext-Host-Config-CLI-and-Observability]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]]
