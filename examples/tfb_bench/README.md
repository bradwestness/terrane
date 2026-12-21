# `examples/tfb_bench` — Multi-Core HTTP/1.1 & TechEmpower Framework Benchmarks

Full **TechEmpower Framework Benchmarks (TFB)** server using `ext/bench/http` for multi-threaded
HTTP/1.1 keep-alive/pipelining load generation, 100% self-hosted in Terrane with zero libc or
runtime dependencies.

## Architecture

- **Multi-Core `SO_REUSEPORT` Worker Pool (`ext/http/server` + `std/async/atomic`):** Spawns `N`
  OS threads (`thread.spawn`), each binding its own `SO_REUSEPORT` listener (`listen` backlog
  `4096`) with kernel-level connection sharding and `TCP_NODELAY` + `MSG_NOSIGNAL`/`SO_NOSIGPIPE`.
- **Non-Blocking `poll()` Multiplexing & HTTP/1.1 Pipelining:** Each worker owns a fixed-capacity
  `ConnPool` with pre-allocated read/write slabs (`8 KB` / `32 KB` per slot), zero-allocation
  `recv_into`, zero-allocation span request parsing (`std/http/wire::parse_request_span_at`),
  batched write coalescing (`push_fast_response_slice`), and per-batch `(arena_scope ...)` O(1)
  memory reclamation (**0 bytes/sec permanent heap growth**).
- **1 Hz Cached RFC 7231 `Date` Header:** `std/http/wire::format_http_date` refreshes the 29-byte
  IMF-fixdate header in-place at most once per second per worker alongside `Server: Terrane`.
- **Async-Signal-Safe Graceful Shutdown:** `std/http/serve::signal_fd` (`signalfd4` on Linux,
  `kqueue` `EVFILT_SIGNAL` on macOS) wakes every worker's `poll()` loop immediately on `SIGINT` or
  `SIGTERM`, closes sockets cleanly, joins all threads, and exits with code `0`.
- **Pave Templates + Embedded Native-AOT SQLite 3.55.0:** `/db`, `/queries`, `/fortunes`, and
  `/updates` execute real parameterized SQLite 3.55.0 queries/transactions (`ext/sqlite/db`), and
  `/fortunes` sorts ascending by UTF-8 message and renders through compile-time verified **Pave**
  `views/fortunes.html` + `views/fortune_row.html` templates with automatic XSS escaping.

## Endpoints

| Test | Route | Content-Type | Notes |
| --- | --- | --- | --- |
| 6 — Plaintext | `GET /plaintext` | `text/plain` | `Hello, World!` with HTTP/1.1 pipelining + write coalescing |
| 1 — JSON | `GET /json` | `application/json` | Dynamically serialized `{"message":"Hello, World!"}` |
| 2 — Single Query | `GET /db` | `application/json` | 1 random `SELECT` from 10,000-row `World` SQLite table |
| 3 — Multi-Query | `GET /queries?queries=N` | `application/json` | `N` (`1..=500`) random `SELECT`s from `World` |
| 4 — Fortunes | `GET /fortunes` | `text/html; charset=utf-8` | SQLite `Fortune` + extra row + UTF-8 sort + Pave XSS-escaped HTML |
| 5 — Updates | `GET /updates?queries=N` | `application/json` | `N` (`1..=500`) transactional `SELECT` + `UPDATE`s on `World` |
| Health | `GET /health` | `application/json` | `{"ok":true,"engine":"terrane-native-sqlite-3.55","workers":N}` |

## Quick Start

```bash
# Run the full reproducible verification + benchmark suite:
python3 scripts/bench-techempower.py

# Or build and run server + load generator manually:
terrane build examples/tfb_bench --native -o tfb_bench
./tfb_bench --host 127.0.0.1 --port 8080 --threads 16
./tfb_bench --bench --host 127.0.0.1 --port 8080 --path /plaintext --threads 8 --conns 128 --pipeline 16 --duration 3000
```

## Reference Results (12th Gen Intel Core i9-12900KF, Linux x86-64)

Measured with `python3 scripts/bench-techempower.py` (16 server workers, 8 client threads, 3s per test, 0 errors):

| Benchmark | Throughput | Completed (3s) | Errors | p50 | p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| **Plaintext (`p=16` pipelined)** | **7,493,722 req/s** | 22,481,168 | 0 | 1ms | 1ms |
| **Plaintext (`p=1` keep-alive)** | **1,325,882 req/s** | 3,977,648 | 0 | 1ms | 1ms |
| **JSON (`p=1` dynamic)** | **1,222,930 req/s** | 3,668,792 | 0 | 1ms | 1ms |
| **Single DB (SQLite 3.55)** | **860,784 req/s** | 2,582,354 | 0 | 1ms | 1ms |
| **20 Queries (SQLite 3.55)** | **151,196 req/s** | 453,588 | 0 | 1ms | 2ms |
| **Fortunes (SQLite + Pave HTML)** | **379,564 req/s** | 1,138,694 | 0 | 1ms | 1ms |
| **20 Updates (SQLite 3.55)** | **61,179 req/s** | 183,537 | 0 | 1ms | 4ms |
| **Graceful `SIGTERM` shutdown** | **5.7 ms** (exit `0`) | — | — | — | — |
