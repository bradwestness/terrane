# examples/ruleflow

Verified Payment & Order Event Rules Engine and Kafka Router (`examples/ruleflow`) demonstrating
high-level **VerifiedMark + Z3 business-logic proofs** combined with pure-Terrane multi-broker
Apache Kafka streaming (`ext/kafka/cluster`, RecordBatch v2 + `zstd`) and dynamic policy rules
(`ext/cel/eval`):

- **`ruleflow/engine` (`Only: alloc`, ZERO `net`/`fs`/`io`/`clock`/`rng`):** Pure decision core
  mathematically proved by Z3 for total routing exhaustiveness (`0..=4`), sanctions & fraud-score
  dominance over VIP/auto-approve paths, high-value threshold protection, dynamic CEL escalation
  monotonicity (CEL can escalate to manual review, never downgrade quarantine or DLQ), overflow-safe
  tiered fee math, and conservation of money (`fee_cents + net_cents == amount_cents`).
- **`ruleflow/main` (`Only: alloc, clock, fs, io, net, rng`):** Thin CLI & Kafka consumer/router
  supporting offline `demo` / `eval` commands plus live Kafka `seed` and `run` subcommands using
  `ext/kafka/cluster` (`CODEC_ZSTD` + multi-broker leader/coordinator routing).

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, net`)
- `ext/cel` (allow: `alloc`)
- `ext/rules` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/cache` (allow: `alloc, async, clock, io, rng`)
- `ext/weir` (allow: `alloc, async, clock, io, rng`)
- `examples/ruleflow/rules` (allow: `alloc`)
- `ext/cli` (allow: `alloc, io`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 384 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
