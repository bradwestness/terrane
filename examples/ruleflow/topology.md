# RuleFlow Weir Topology

Human-authored Mermaid stocks-and-flows specification for `examples/ruleflow`, verified by
`terrane gen weir examples/ruleflow/topology.md` and executed at runtime over `ext/weir` +
per-rule `examples/ruleflow/rules/*.trn.v.md` specs.

## Permissions
- Only: `alloc, clock, fs, io, net, rng`

```mermaid
flowchart LR
  payments_in(["Payments Inbound [net]"]) -->|ingest| fraud_valve{"RuleFlow Fraud Valve [damped 20..60 cd=2]"}
  fraud_valve -->|approve @5| approved_ledger[("Approved Ledger [0..1000000] init=0 drain=50")]
  fraud_valve -->|settle @3| settlement_ledger[("Settlement Ledger [0..1000000] init=0 drain=50")]
  fraud_valve -->|review @2| review_queue[("Manual Review Queue [0..100] init=0 drain=10")]
  fraud_valve -->|block @1| quarantine_vault[("Fraud Quarantine [0..100000] init=0 drain=0")]
  approved_ledger -->|settled| settled_sink["Settled Sink [net]"]
  settlement_ledger -->|settled| settled_sink
  review_queue -->|cleared| settled_sink
  review_queue -.->|backpressure| fraud_valve
  fraud_valve ==>|shed_or_invalid| payments_dlq[["Payments DLQ [net]"]]
```
