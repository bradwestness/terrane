# `benchmarks/tfb_bench` — Multi-Core TFB-Inspired HTTP/1.1 & Embedded-SQLite Loopback Benchmark

Multi-core **TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmark** server and built-in
microsecond-latency load generator (`ext/bench/http`), 100% self-hosted in Terrane with zero libc
or external runtime dependencies.

> **Benchmark Methodology & Scope:** TechEmpower FrameworkBenchmarks was archived in March 2026,
> so there is no active external TFB submission target. All numbers below are **TFB-inspired,
> embedded-SQLite, loopback** measurements: `/db`, `/queries`, `/fortunes`, and `/updates` query
> in-process, in-memory **SQLite 3.55.0** per worker over `127.0.0.1` rather than a separate
> networked database server (for networked PostgreSQL, see `ext/postgres` with statement caching
> and Extended Query pipelining). `scripts/bench-techempower.py` pins the server and load generator
> (`wrk --latency` when installed, or `ext/bench/http` with monotonic microsecond histograms) onto
> **disjoint CPU cores** via `taskset -c` on Linux.

## Architecture

- **Multi-Core Worker Pool (`ext/http/server` + `std/async/atomic`):** Spawns `N` OS threads
  (`thread.spawn`), using `SO_REUSEPORT` kernel sharding on Linux and fair shared-listener accept
  batches on macOS (`listen` backlog `4096`), `TCP_NODELAY`, and `MSG_NOSIGNAL`/`SO_NOSIGPIPE`.
- **Two Kernel Event Loops (`epoll`/`kqueue` Default + Opt-In Linux `io_uring` `--uring`):**
  - **Default (`pool_new`):** `O(ready)` `epoll` (Linux) / `kqueue` (macOS) / `WSAPoll` (Windows)
    with zero-copy `net.tcp_write_slice`, `O(1)` free-slot stack, and up to `16,384` slots per
    worker (verified at **10,000 simultaneous open connections on a single worker thread**).
  - **Opt-In Linux `io_uring` (`--uring` -> `pool_new_uring`):** `SINGLE_ISSUER | DEFER_TASKRUN |
    COOP_TASKRUN`, sparse `IORING_REGISTER_FILES` direct descriptors, `IORING_REGISTER_PBUF_RING` +
    `IORING_RECV_MULTISHOT`, 512-entry batched SQEs, zero-copy direct slabs, and transparent
    fallback to `epoll`/`kqueue`/`WSAPoll` on macOS, Windows, or restricted kernels.
- **Zero-Allocation Hot Path & Constant Memory:** Pre-allocated per-slot read/write slabs,
  single-pass zero-allocation HTTP/1.1 span parsing (`std/http/wire::parse_request_span_at`),
  pre-rendered response templates with O(1) per-second RFC 7231 `Date` updates, pipelined response
  coalescing, and per-batch `(arena_scope ...)` O(1) reclamation (**0 bytes/sec permanent heap
  growth**).
- **Async-Signal-Safe Graceful Shutdown:** `std/http/serve::signal_fd` (`signalfd4` on Linux,
  `kqueue` `EVFILT_SIGNAL` on macOS) wakes every worker immediately on `SIGINT`/`SIGTERM`, drains
  cleanly, joins all threads, and exits with code `0`.
- **Pave Streaming Templates + Embedded Native-AOT SQLite 3.55.0:** `/db`, `/queries`, `/fortunes`,
  and `/updates` run parameterized in-memory SQLite 3.55.0 queries (`ext/sqlite/db`), and
  `/fortunes` renders UTF-8-sorted, XSS-escaped HTML via streaming **Pave** `views/*.html`
  templates.

## Endpoints

| Route | Content-Type | Notes |
| --- | --- | --- |
| `GET /plaintext` | `text/plain` | `Hello, World!` with HTTP/1.1 pipelining + pre-rendered response template |
| `GET /json` | `application/json` | Dynamically serialized `{"message":"Hello, World!"}` |
| `GET /db` | `application/json` | 1 random `SELECT` from 10,000-row in-memory `World` SQLite table |
| `GET /queries?queries=N` | `application/json` | `N` (`1..=500`) random `SELECT`s from in-memory `World` |
| `GET /fortunes` | `text/html; charset=utf-8` | In-memory SQLite `Fortune` + extra row + UTF-8 sort + Pave XSS-escaped HTML |
| `GET /updates?queries=N` | `application/json` | `N` (`1..=500`) transactional `SELECT` + `UPDATE`s on in-memory `World` |
| `GET /health` | `application/json` | `{"ok":true,"engine":"terrane-native-sqlite-3.55","workers":N}` |

## Quick Start

```bash
# Run the separate-core loopback suite (uses `wrk --latency` if installed, else built-in microsecond loadgen):
python3 scripts/bench-techempower.py

# Explicitly select `wrk` or `io_uring` and custom disjoint CPU core ranges (Linux):
python3 scripts/bench-techempower.py --driver wrk --server-threads 8 --client-threads 8 --server-cpus 0-7 --client-cpus 8-15
python3 scripts/bench-techempower.py --uring --server-threads 8 --client-threads 8

# Or verify, build, and run server + load generator manually:
terrane verify benchmarks/tfb_bench
terrane build benchmarks/tfb_bench --native -o tfb_bench

# Default epoll/kqueue server:
./tfb_bench --host 127.0.0.1 --port 8080 --threads 8 --max-conns 256

# Opt-in Linux io_uring server (falls back transparently on macOS/Windows):
./tfb_bench --host 127.0.0.1 --port 8080 --threads 8 --max-conns 256 --uring

# Built-in microsecond-latency HTTP/1.1 keep-alive / pipelining load generator:
./tfb_bench --bench --host 127.0.0.1 --port 8080 --path /plaintext --threads 8 --conns 128 --pipeline 16 --duration 2000
```

## Reference Results (TFB-Inspired, Embedded SQLite 3.55.0, Separate-Core Loopback)

Measured on **12th Gen Intel Core i9-12900KF (24 logical CPUs, Linux x86-64)** with strict
separate-core pinning (`taskset -c 0-7` for 8 server workers, `taskset -c 8-15` for 8 client
threads, 2 s per case, 128 conns HTTP / 64 conns embedded SQLite, `ext/bench/http` microsecond
histogram, 0 errors across all runs):

### `epoll` (Default) — 8 Workers (`CPUs 0-7`) vs 8 Client Threads (`CPUs 8-15`)

| Benchmark | Throughput | Errors | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| **Plaintext (`p=16` pipelined)** | **8,346,520 req/s** | 0 | 200 µs | 390 µs | 700 µs |
| **Plaintext (`p=1` keep-alive)** | **1,597,264 req/s** | 0 | 80 µs | 150 µs | 190 µs |
| **JSON (`p=1` dynamic)** | **1,470,736 req/s** | 0 | 90 µs | 160 µs | 200 µs |
| **Single DB (embedded SQLite 3.55)** | **810,892 req/s** | 0 | 70 µs | 140 µs | 240 µs |
| **20 Queries (embedded SQLite 3.55)** | **113,314 req/s** | 0 | 500 µs | 1.00 ms | 1.20 ms |
| **Fortunes (embedded SQLite + Pave HTML)** | **392,821 req/s** | 0 | 150 µs | 290 µs | 480 µs |
| **20 Updates (embedded SQLite 3.55)** | **38,651 req/s** | 0 | 1.50 ms | 2.90 ms | 4.00 ms |
| **Graceful `SIGTERM` shutdown** | **5.6 ms** (exit `0`) | — | — | — | — |

### `--uring` (`io_uring` PBUF Ring + Multishot Recv + Fixed Files) — 8 Workers (`CPUs 0-7`) vs 8 Client Threads (`CPUs 8-15`)

| Benchmark | Throughput | Errors | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| **Plaintext (`p=16` pipelined)** | **6,267,160 req/s** | 0 | 310 µs | 570 µs | 700 µs |
| **Plaintext (`p=1` keep-alive)** | **1,216,898 req/s** | 0 | 110 µs | 160 µs | 190 µs |
| **JSON (`p=1` dynamic)** | **1,285,162 req/s** | 0 | 100 µs | 170 µs | 200 µs |
| **Single DB (embedded SQLite 3.55)** | **746,333 req/s** | 0 | 80 µs | 170 µs | 200 µs |
| **20 Queries (embedded SQLite 3.55)** | **110,960 req/s** | 0 | 490 µs | 1.00 ms | 1.30 ms |
| **Fortunes (embedded SQLite + Pave HTML)** | **348,916 req/s** | 0 | 170 µs | 390 µs | 440 µs |
| **20 Updates (embedded SQLite 3.55)** | **38,653 req/s** | 0 | 1.50 ms | 2.60 ms | 3.70 ms |
| **Graceful `SIGTERM` shutdown** | **4.6 ms** (exit `0`) | — | — | — | — |
