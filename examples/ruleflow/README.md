# RuleFlow — Verified Weir Event Rules Engine & Kafka Router

**RuleFlow** (`examples/ruleflow`) demonstrates how **Terrane** combines the **Weir** stocks-and-flows
framework (**`ext/weir`** + `terrane gen weir`), the generic Z3-verifiable NRules-style production
rules library (**`ext/rules/core`**), **high-level VerifiedMark + Z3 domain proofs**, **compile-time
least-privilege capability ceilings**, **dynamic CEL policy rules** (`ext/cel`), and **pure-Terrane
multi-broker Apache Kafka streaming** (`ext/kafka/cluster` with RecordBatch v2 CRC32C and `zstd`
compression).

## Weir Stocks-and-Flows Topology ([`topology.md`](topology.md))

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

## Architecture & Per-Rule VerifiedMark Specs

Each business rule lives in its own ~20-line VerifiedMark spec under `rules/` (NRules-style
1-file-per-rule ownership), quarantined under `Only: alloc` (zero `net`, `fs`, `io`, `clock`, or
`rng`). `engine.trn.v.md` composes all 7 rule specs through `ext/rules/core::agenda_merge`, while
`weir.trn.v.md` wires the topology stocks, backpressure damping valve, deterministic what-if
simulator, and zero-Node Pave control-plane UI:

| Module | Permissions Ceiling | Role |
| --- | --- | --- |
| [`topology.md`](topology.md) | `Only: alloc, clock, fs, io, net, rng` | Human-authored Mermaid Weir topology validated by `terrane gen weir` |
| [`weir.trn.v.md`](weir.trn.v.md) | `Only: alloc` | Weir `WeirGraph`, live `WeirEngine` bridge, what-if simulator, and zero-Node Pave control-plane dashboard |
| [`rules/_plate.trn.v.md`](rules/_plate.trn.v.md) | `Only: alloc` | 7 individual per-rule specs (`sanctions_block`, `fraud_score_block`, `high_value_review`, `elevated_risk_review`, `cel_policy_escalate`, `standard_auto_approve`, `vip_fast_track`) |
| [`engine.trn.v.md`](engine.trn.v.md) | `Only: alloc` | Composes all 7 rule specs via `ext/rules/core` (`FactMemory`, `agenda_merge`, `agenda_has_conflict`, `RuleAudit`), computes tiered fees, and emits enriched RFC 8259 JSON |
| [`main.trn.v.md`](main.trn.v.md) | `Only: alloc, clock, fs, io, net, rng` | Thin CLI, Weir simulator/monitor dashboard & Kafka cluster consumer/producer (`demo`, `eval --trace`, `simulate`, `monitor`, `seed`, `run`) |

## What Z3 Proves About the Business Logic

Every proof below is verified mathematically across **all** 64-bit integer inputs by `terrane verify`:

1. **Total Routing Exhaustiveness:** Every event routes to a canonical topic `0..=4`
   (`payments.approved`, `payments.settlement`, `payments.review`, `payments.quarantine`,
   `payments.dlq`).
2. **Sanctions & High-Risk Dominance:** Sanctioned accounts or `risk_score >= 80` **always**
   route to `payments.quarantine` — regardless of VIP tier, low amount, or dynamic CEL overrides.
3. **High-Value Protection:** Amounts `>= $10,000` (`1,000,000` cents) or `risk_score >= 50`
   can **never** auto-approve.
4. **Dynamic CEL Monotonicity:** User-supplied `ext/cel` predicates (e.g.
   `country != 'US' && amount_cents >= 50000`) can escalate clean transactions to
   `payments.review`, fail closed on expression errors, and are **proved unable to downgrade**
   quarantined or invalid events.
5. **Rule Conflict Freedom:** `rules_are_conflict_free` uses `ext/rules/core::agenda_has_conflict`
   to prove across all 64-bit inputs that no two rules can ever fire at the same dominance tier
   and priority with conflicting actions.
6. **Conservation of Money:** Ceiling-rounded tiered fee calculation (`150..=390` bps) is proved
   overflow-free up to `$10,000,000` and satisfies `fee_cents + net_cents == amount_cents` for
   every valid event.

## Quick Start

```bash
# 1. Formally verify ext/rules and RuleFlow Z3 contracts + run unit tests
terrane verify plates/ext/rules
terrane test plates/ext/rules
terrane verify examples/ruleflow
terrane test examples/ruleflow

# 2. Run the offline showcase (no broker required)
terrane run examples/ruleflow -- demo

# 3. Run Weir deterministic "what-if" burst simulation (text, json, or csv)
terrane run examples/ruleflow -- simulate --ticks 20 --inflow 120 --format json

# 4. Launch the zero-Node Pave Weir Control-Plane Dashboard (HTML + JSON + SSE)
terrane run examples/ruleflow -- monitor --port 8090

# 5. Evaluate a single JSON event (or add --trace for the full forward-chaining audit log)
terrane run examples/ruleflow -- eval --trace \
  --cel "country != 'US' && amount_cents >= 50000" \
  --event '{"event_id":"e1","account_id":"a1","amount_cents":75000,"currency":"EUR","country":"DE","risk_score":15,"tier":"standard","sanctioned":false}'

# 4. Build native binary and run against a real Kafka broker (e.g. apache/kafka:3.9.0)
terrane build examples/ruleflow --native -o /tmp/ruleflow
/tmp/ruleflow seed --broker 127.0.0.1:9092 --codec zstd
/tmp/ruleflow run  --broker 127.0.0.1:9092 --max-events 6 --codec zstd

# 5. Or run the automated Testcontainers live-Kafka integration test
terrane run integration/containers/ruleflow
```
