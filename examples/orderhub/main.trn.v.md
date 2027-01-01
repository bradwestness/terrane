# orderhub/main

CLI and multi-source **WeirHost + WeirHttpHost** service entrypoint for **Northstar Wholesale
B2B Order Hub (`examples/orderhub`)**.

Supports:
- `demo` — 100% offline showcase (zero Docker needed) exercising Z3-verified B2B pricing & rules,
  hybrid rules + probabilistic decision valve (short-circuit vs. calibrated scoring vs. abstention),
  and deterministic Weir burst simulation.
- `simulate [--ticks N] [--inflow N] [--format text|json|csv]` — deterministic Weir what-if simulation.
- `serve [--port 8080]` — unified `WeirHost` + `WeirHttpHost` service consuming Kafka (`orders.edi`),
  NATS (`warehouse.events`), PostgreSQL `FOR UPDATE SKIP LOCKED` jobs (`erp.sync`), and periodic
  credit-sync ticks while serving `GET/POST /api/orders`, `POST /webhooks/checkout`, `/healthz`,
  `/readyz`, `/api/workers`, `/metrics`, and the zero-Node Pave Control-Plane UI.
- `seed` — injects realistic B2B wholesale orders across Kafka, NATS, PostgreSQL jobs, and Redis
  credit-tier cache for live `terrane dev examples/orderhub --compose` exploration.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/odata` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/decision` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)
- `ext/nats` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/weir` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `orderhub/core` (allow: `alloc`)
- `orderhub/weir` (allow: `alloc`)
- `orderhub/store` (allow: `alloc, clock, fs, net, rng`)
- `orderhub/odata` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 704 KB
- Memory: <= 16 MB
- Fuel: <= 60,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `parse_endpoint_host(raw: bytes, fallback: bytes) -> bytes`
Extracts the host portion from `scheme://user:pass@host:port/path` or `host:port`, falling back
to `fallback` when empty.
- Returns `len(result) >= 1`

| raw | fallback | returns |
| --- | --- | --- |
| "127.0.0.1:9092" | "localhost" | "127.0.0.1" |
| "nats://127.0.0.1:4222" | "localhost" | "127.0.0.1" |
| "postgres://orderhub:secret@127.0.0.1:5432/orderhub" | "localhost" | "127.0.0.1" |
| "" | "127.0.0.1" | "127.0.0.1" |

### `parse_endpoint_port(raw: bytes, fallback: int) -> int`
Extracts the TCP port (`1..=65535`) from `scheme://user:pass@host:port/path` or `host:port`,
returning `fallback` (clamped `1..=65535`) when omitted or invalid.
- Returns `1 <= result <= 65535`

| raw | fallback | returns |
| --- | --- | --- |
| "127.0.0.1:9092" | 9092 | 9092 |
| "nats://127.0.0.1:4222" | 4222 | 4222 |
| "postgres://orderhub:secret@127.0.0.1:5432/orderhub" | 5432 | 5432 |
| "localhost" | 6379 | 6379 |

### `main(args: bytes) -> int`
Runs the `orderhub` CLI (`demo`, `simulate`, `serve`, `seed`, `--help`, `--version`).
- Returns `result >= 0`
- Unchecked: `CLI and live multi-source WeirHost + WeirHttpHost service entrypoint; verified by unit tests and multi-broker E2E`
