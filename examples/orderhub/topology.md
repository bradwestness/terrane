# Northstar Wholesale B2B Order Hub Topology

Human-authored Mermaid Weir topology for `examples/orderhub` validated by
`terrane gen weir examples/orderhub/topology.md`. Four heterogeneous signal sources feed a single
damped hybrid rules + probabilistic decision valve routing orders across bounded fulfillment,
manual ops review (with backpressure damping), credit hold, and automatic DLQ stocks.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

```mermaid
flowchart LR
  checkout_api(["Storefront HTTP & Webhooks [http]"]) -->|ingest| order_valve{"B2B Order Decision Valve [damped 15..50 cd=2]"}
  edi_kafka(["Partner EDI Kafka [net]"]) -->|ingest| order_valve
  warehouse_nats(["Warehouse NATS Events [net]"]) -->|ingest| order_valve
  erp_pg_jobs(["ERP Postgres Jobs [net]"]) -->|ingest| order_valve
  order_valve -->|fulfill @5| fulfillment_queue[("Fulfillment Queue [0..100000] init=0 drain=50")]
  order_valve -->|review @2| ops_review[("Manual Ops Review [0..100] init=0 drain=10")]
  order_valve -->|hold @1| credit_hold[("Credit Hold Vault [0..50000] init=0 drain=0")]
  fulfillment_queue -->|dispatch| fulfillment_sink["Fulfillment Kafka & NATS [net]"]
  ops_review -->|escalated| erp_outbox_sink["PostgreSQL ERP Outbox [net]"]
  credit_hold -->|held| erp_outbox_sink
  ops_review -.->|backpressure| order_valve
  order_valve ==>|shed_or_invalid| order_dlq[["Order DLQ Outbox [net]"]]
```
