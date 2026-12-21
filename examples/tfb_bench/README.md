# `examples/tfb_bench` — Multi-Core HTTP/1.1, Linux `io_uring` & TechEmpower Benchmarks

Full **TechEmpower Framework Benchmarks (TFB)** HTTP/1.1 server and built-in multi-threaded load
generator (`ext/bench/http`), 100% self-hosted in Terrane with zero libc or external runtime
dependencies.

## Architecture

- **Multi-Core `SO_REUSEPORT` Worker Pool (`ext/http/server` + `std/async/atomic`):** Spawns `N`
  OS threads (`thread.spawn`), each binding its own `SO_REUSEPORT` listener (`listen` backlog
  `4096`) with kernel-level connection sharding, `TCP_NODELAY`, and `MSG_NOSIGNAL`/`SO_NOSIGPIPE`.
- **Two Kernel Event Loops (`epoll`/`kqueue` Default + Opt-In Linux `io_uring` Multishot `--uring`):**
  - **Default (`pool_new`):** `O(ready)` `epoll` (Linux) / `kqueue` (macOS) / `WSAPoll` (Windows)
    with zero-copy `net.tcp_write_slice`, `O(1)` free-slot stack, and up to `16,384` slots per
    worker (verified at **10,000 simultaneous open connections on a single worker thread**).
  - **Opt-In Linux `io_uring` (`--uring` -> `pool_new_uring`):** Multishot `IORING_OP_ACCEPT`
    (`IORING_ACCEPT_MULTISHOT` + `SOCK_NONBLOCK|SOCK_CLOEXEC`), batched `IORING_OP_RECV` /
    `IORING_OP_SEND` / `IORING_OP_CLOSE` / `IORING_OP_POLL_ADD`, generation-tagged slab safety, and
    transparent fallback to `epoll`/`kqueue`/`WSAPoll` on macOS, Windows, or restricted kernels.
- **Zero-Allocation Hot Path & Constant Memory:** Pre-allocated per-slot read/write slabs,
  zero-allocation span request parsing (`std/http/wire::parse_request_span_at`), pipelined response
  coalescing, 1 Hz cached RFC 7231 `Date` header, and per-batch `(arena_scope ...)` O(1) reclamation
  (**0 bytes/sec permanent heap growth**).
- **Async-Signal-Safe Graceful Shutdown:** `std/http/serve::signal_fd` (`signalfd4` on Linux,
  `kqueue` `EVFILT_SIGNAL` on macOS) wakes every worker immediately on `SIGINT`/`SIGTERM`, drains
  cleanly, joins all threads, and exits with code `0`.
- **Pave Streaming Templates + Embedded Native-AOT SQLite 3.55.0:** `/db`, `/queries`, `/fortunes`,
  and `/updates` run real parameterized SQLite 3.55.0 queries (`ext/sqlite/db`), and `/fortunes`
  renders UTF-8-sorted, XSS-escaped HTML via streaming **Pave** `views/*.html` templates.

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

# Or verify, build, and run server + load generator manually:
terrane verify examples/tfb_bench
terrane build examples/tfb_bench --native -o tfb_bench

# Default epoll/kqueue server:
./tfb_bench --host 127.0.0.1 --port 8080 --threads 16 --max-conns 256

# Opt-in Linux io_uring multishot server (falls back transparently on macOS/Windows):
./tfb_bench --host 127.0.0.1 --port 8080 --threads 16 --max-conns 256 --uring

# Built-in HTTP/1.1 keep-alive / pipelining load generator:
./tfb_bench --bench --host 127.0.0.1 --port 8080 --path /plaintext --threads 8 --conns 128 --pipeline 16 --duration 3000
```

## Reference Results (12th Gen Intel Core i9-12900KF, Linux x86-64)

### Full 16-Worker Suite (`epoll` + Native Codegen Optimizer)

| Benchmark | Throughput | Errors | p50 | p99 |
| --- | ---: | ---: | ---: | ---: |
| **Plaintext (`p=16` pipelined)** | **9,730,000 req/s** | 0 | 1ms | 1ms |
| **Plaintext (`p=1` keep-alive)** | **1,325,882 req/s** | 0 | 1ms | 1ms |
| **JSON (`p=1` dynamic)** | **1,430,000 req/s** | 0 | 1ms | 1ms |
| **Single DB (SQLite 3.55)** | **1,050,000 req/s** | 0 | 1ms | 1ms |
| **Fortunes (SQLite + Pave HTML)** | **497,000 req/s** | 0 | 1ms | 1ms |
| **20 Updates (SQLite 3.55)** | **66,000 req/s** | 0 | 1ms | 4ms |
| **C10K (10,000 simultaneous sockets, 1 worker)** | `143 ms` accept, `0.19 ms` req | 0 | — | — |
| **Graceful `SIGTERM` shutdown** | **5.7 ms** (exit `0`) | — | — | — |

### Head-to-Head `epoll` vs `--uring` (4 Workers, 64 Connections, 2s)

| Benchmark | `epoll` (default) | `--uring` (multishot `io_uring`) | Speedup |
| --- | ---: | ---: | ---: |
| **`/plaintext` (`p=1`)** | 770,756 req/s | **909,557 req/s** | **+18.0%** |
| **`/json` (`p=1`)** | 767,415 req/s | **863,160 req/s** | **+12.5%** |
| **`/plaintext` (`p=16`)** | 4,873,624 req/s | **4,759,600 req/s** | parity |
