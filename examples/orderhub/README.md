# Northstar Wholesale — B2B Order Hub (`examples/orderhub`)

A production-grade **Weir** reference case study showing a real-world B2B wholesale order processing hub in a single, Z3-verified Terrane binary (`541 KB` Wasm / zero-dependency `FROM scratch` native executable).

## What It Demonstrates

1. **Four heterogeneous signal sources + HTTP API in one binary (`WeirHost` + `WeirHttpHost`):**
   - **Storefront HTTP & Webhooks** (`POST /api/orders`, `POST /webhooks/checkout`, `GET /api/orders`)
   - **Partner EDI on Apache Kafka** (`orders.edi` via `ext/weir/conn_kafka`)
   - **Warehouse Events on NATS** (`warehouse.events` via `ext/weir/conn_nats`)
   - **ERP Back-Office Jobs in PostgreSQL** (`erp.sync` via `ext/weir/conn_pg_jobs` using `FOR UPDATE SKIP LOCKED`)
2. **PostgreSQL Persistence + Transactional Outbox (`orderhub/store`):**
   - Atomically upserts every evaluated purchase order into `orderhub_orders` **and** writes a relay event to `_terrane_outbox` inside a single PostgreSQL transaction (`ext/postgres/client::pg_with_tx` + `ext/jobs/pg_store::pg_outbox_insert`).
   - Optional **Redis L2 buyer credit-tier cache** (`ext/redis/client` + `ext/weir/cache` Fail-Safe pattern).
3. **Per-Worker Fault Isolation:**
   - Each background consumer runs on its own OS thread with an independent `CircuitBreaker` and AWS full-jitter exponential backoff.
   - Stopping Kafka or NATS trips **only** that worker into `backoff` / `circuit_open` (visible live at `GET /api/workers` and `/metrics`), while `GET /healthz`, `POST /api/orders`, and sibling consumers keep serving uninterrupted.
4. **Z3-Verified Financial & Policy Invariants (`orderhub/core`, `Only: alloc`):**
   - Tiered wholesale volume discounts (`0% / 5% / 10% / 15%`) and exact conservation of money (`subtotal - discount + tax == total`) proved overflow-free.
   - Blocked-buyer, `risk_score >= 75`, and credit-limit dominance (`ROUTE_CREDIT_HOLD`), plus `$25,000+` bulk-order and out-of-stock protection (`ROUTE_OPS_REVIEW`) proved across every possible input.
5. **Rules-First Hybrid Decision Valve (`ext/weir/valve_decision`):**
   - Deterministic Z3-proved rules short-circuit clear-cut orders in microseconds with **zero model calls**.
   - Borderline/rush POs fall through to a pluggable probabilistic `ScorerFn` (deterministic calibrated offline scorer by default, or any live OpenAI-compatible/Ollama endpoint via `ORDERHUB_LLM_URL`) gated by Z3-proved confidence (`>= 75%`) and top-2 margin (`>= 15%`) floors—abstaining safely to `ops_review` when uncertain.

## Architecture Topology

See [`topology.md`](topology.md) for the live Mermaid `flowchart LR` source (11 nodes, 12 edges with an explicit hysteresis damping feedback loop from `ops_review` back to `order_valve`).

## Quick Start (100% Offline — Zero Docker Needed)

```bash
# 1. Verify all 4 modules with Z3 (386 proofs) and run unit tests
terrane verify examples/orderhub
terrane test examples/orderhub

# 2. Run the offline multi-source + hybrid decision valve + burst simulation demo
terrane run examples/orderhub -- demo

# 3. Run deterministic Weir what-if simulations (text, json, or csv)
terrane run examples/orderhub -- simulate --ticks 20 --inflow 80
terrane run examples/orderhub -- simulate --ticks 20 --inflow 80 --format json

# 4. Start the HTTP API + Control-Plane UI locally (no backing containers required)
terrane run examples/orderhub -- serve --port 8080
```

Then visit `http://127.0.0.1:8080/` for the built-in Weir Control-Plane UI, or test the API:

```bash
curl -s http://127.0.0.1:8080/healthz
curl -s http://127.0.0.1:8080/api/workers
curl -s -X POST http://127.0.0.1:8080/api/orders \
  -H 'content-type: application/json' \
  -d '{"order_id":"PO-7001","buyer_id":"acme-corp","subtotal_cents":120000,"qty":20,"tax_bps":800,"credit_limit_cents":500000,"risk_score":10,"buyer_blocked":false,"in_stock":true}'
```

## Full Live Stack with Docker Compose (`Postgres + Kafka + NATS + Redis`)

[`compose.yaml`](compose.yaml) and [`Dockerfile`](Dockerfile) were generated directly via `terrane gen docker examples/orderhub`:

```bash
# Option A: Hot-reload OrderHub natively against containerized Postgres, Kafka, NATS, and Redis
terrane dev examples/orderhub --compose -- serve --port 8080

# Seed live orders across PostgreSQL jobs, Kafka orders.edi, NATS warehouse.events, and Redis
DATABASE_URL=postgres://terrane:terrane@127.0.0.1:5432/app \
KAFKA_BROKERS=127.0.0.1:9092 \
NATS_URL=nats://127.0.0.1:4222 \
REDIS_URL=redis://127.0.0.1:6379 \
  terrane run examples/orderhub -- seed

# Query persisted orders from PostgreSQL
curl -s http://127.0.0.1:8080/api/orders

# Option B: Build and run the entire stack (including FROM scratch orderhub container)
docker compose -f examples/orderhub/compose.yaml up --build
```

### Trying Fault Isolation Live

While the Compose stack is running, stop Kafka without touching OrderHub:

```bash
docker compose -f examples/orderhub/compose.yaml stop kafka
curl -s http://127.0.0.1:8080/healthz      # Still 200 OK!
curl -s http://127.0.0.1:8080/api/workers  # edi-kafka in backoff/circuit_open; warehouse-nats & erp-pg-jobs healthy
docker compose -f examples/orderhub/compose.yaml start kafka
# edi-kafka auto-recovers via HALF_OPEN probe and resumes consuming orders.edi!
```

### OData v4 ERP & Analytics API (`ext/odata` + `ext/query`)

OrderHub exposes a first-class OData v4 read feed backed by the public top-level contract [`metadata.csdl.xml`](metadata.csdl.xml) and companion [`orderhub.http`](orderhub.http), compiling `$select` / `$filter` (`CEL1`) / `$orderby` / `$top` / `$skip` / `$count` into column-projected PostgreSQL SQL (never `SELECT *`), with automatic in-memory evaluation when running offline without `DATABASE_URL`:

```bash
# OData v4 Service Document & CSDL XML $metadata contract
curl -s http://127.0.0.1:8080/odata
curl -s http://127.0.0.1:8080/odata/\$metadata

# Column-projected + CEL1-filtered Orders query with @odata.count
curl -s "http://127.0.0.1:8080/odata/Orders?\$select=order_id,buyer_id,total_cents&\$filter=total_cents+ge+150000+and+route+eq+'fulfill'&\$count=true"

# Enable the zero-CDN OData v4 Query Builder in dev (disabled fail-closed 404 by default)
ORDERHUB_PLAYGROUND=1 terrane run examples/orderhub -- serve --port 8080
# Open http://127.0.0.1:8080/odata/playground
```

### Optional Live LLM Decision Scorer

Point OrderHub at any local Ollama or OpenAI-compatible logprobs endpoint:

```bash
ORDERHUB_LLM_URL=http://127.0.0.1:11434/v1 \
ORDERHUB_LLM_MODEL=llama3.2 \
  terrane run examples/orderhub -- serve --port 8080
```
