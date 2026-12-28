# orderhub

**Northstar Wholesale B2B Order Hub (`examples/orderhub`)** — a production-grade **Weir**
multi-source / multi-sink reference case study demonstrating:

- **Four heterogeneous signal sources** in one `WeirHost` + `WeirHttpHost` binary: HTTP storefront
  checkout API & webhooks (`POST /api/orders`, `POST /webhooks/checkout`), Apache Kafka
  (`orders.edi`), NATS (`warehouse.events`), and PostgreSQL `FOR UPDATE SKIP LOCKED` durable jobs
  (`erp.sync` via `ext/weir/conn_pg_jobs`) plus a periodic credit-check interval poller.
- **Per-worker fault isolation:** each background source runs on its own OS thread with an
  independent `CircuitBreaker` and AWS full-jitter backoff; broker outages never affect `/healthz`
  or synchronous HTTP order intake.
- **Z3-verified B2B order core (`orderhub/core`, `Only: alloc`):** proves blocked-buyer and
  credit-limit dominance, `$25,000+` bulk-order protection, overflow-safe tiered wholesale volume
  discounts, and exact conservation of money (`subtotal - discount + tax == total`).
- **Rules-first Hybrid Decision Valve (`ext/weir/valve_decision`):** deterministic rules short-circuit
  clear-cut orders with zero model calls; borderline/rush POs fall through to a pluggable
  probabilistic `ScorerFn` (calibrated offline mock or live Ollama/OpenAI-compatible endpoint) with
  Z3-proved confidence floors and safe abstention to manual ops review.
- **PostgreSQL persistence + transactional outbox + Redis L2 Fail-Safe cache (`orderhub/store`):**
  atomically commits `orderhub_orders` and `_terrane_outbox` inside `pg_with_tx`, caches buyer
  credit tiers via `ext/weir/cache` + `ext/redis/client`, and runs locally via `terrane dev --compose`.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/odata` (allow: `alloc`)
- `ext/cli` (allow: `alloc, io`)
- `ext/http` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/cache` (allow: `alloc`)
- `ext/decision` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)
- `ext/nats` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/weir` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## OData
- Metadata: `metadata.csdl.xml`
- Endpoint: `/odata`
- Namespace: `Northstar`
- EntitySet: `Orders`
- Table: `orderhub_orders`
- Dialect: `postgres`
- Key: `order_id`

## Limits
- Wasm size: <= 640 KB
- Memory: <= 16 MB
- Fuel: <= 60,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
