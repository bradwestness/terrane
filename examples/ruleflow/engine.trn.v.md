# examples/ruleflow/engine

Pure, zero-I/O (`Only: alloc`) payment event rules engine, tiered fee calculator, and JSON/CEL
transformer with Z3-verified domain invariants:

- **Total Routing Exhaustiveness:** Every input maps to a canonical destination route `0..=4`
  (`payments.approved`, `payments.settlement`, `payments.review`, `payments.quarantine`,
  `payments.dlq`).
- **Sanctions & High-Risk Dominance:** Sanctioned accounts or `risk_score >= 80` ALWAYS route to
  `ROUTE_FRAUD_QUARANTINE` (`3`), regardless of VIP tier, low amount, or dynamic CEL flags.
- **High-Value Protection:** Transactions `>= $10,000` (`1,000,000` cents) or `risk_score >= 50`
  can NEVER route to `ROUTE_AUTO_APPROVE` (`0`).
- **Dynamic CEL Monotonicity:** User-supplied `ext/cel` predicates can escalate clean transactions
  to `ROUTE_MANUAL_REVIEW` (`2`), and are mathematically proved unable to bypass sanctions,
  fraud quarantine, high-value guards, or DLQ validation.
- **Conservation of Money:** Fee calculation is overflow-free, bounded (`0 <= fee <= amount`), and
  satisfies `fee_cents + net_cents == amount_cents` for every valid event.

## Constants
- `ROUTE_AUTO_APPROVE = 0`
- `ROUTE_STANDARD_SETTLE = 1`
- `ROUTE_MANUAL_REVIEW = 2`
- `ROUTE_FRAUD_QUARANTINE = 3`
- `ROUTE_DLQ = 4`
- `TIER_STANDARD = 0`
- `TIER_PREMIUM = 1`
- `TIER_VIP = 2`
- `MAX_AMOUNT_CENTS = 1000000000`
- `HIGH_VALUE_THRESHOLD = 1000000`
- `AUTO_APPROVE_MAX_STANDARD = 100000`
- `AUTO_APPROVE_MAX_VIP = 500000`
- `FRAUD_HARD_BLOCK_SCORE = 80`
- `REVIEW_RISK_SCORE = 50`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)
- `ext/rules` (allow: `alloc`)
- `examples/ruleflow/rules` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `parse_tier(tier_str: bytes) -> int`
Maps customer tier labels (`"vip"`, `"premium"`, or default `"standard"`) to canonical tier IDs
`0..=2`.
- Returns `0 <= result <= 2`

| tier_str | returns |
| --- | --- |
| "standard" | 0 |
| "premium" | 1 |
| "vip" | 2 |
| "unknown" | 0 |

### `route_topic(route: int) -> bytes`
Maps canonical route code `0..=4` to its Kafka destination topic name (defaulting to
`"payments.dlq"` for out-of-range codes).
- Returns `len(result) >= 12`

| route | returns |
| --- | --- |
| 0 | "payments.approved" |
| 1 | "payments.settlement" |
| 2 | "payments.review" |
| 3 | "payments.quarantine" |
| 4 | "payments.dlq" |
| 99 | "payments.dlq" |

### `route_name(route: int) -> bytes`
Maps canonical route code `0..=4` to a concise human-readable action label.
- Returns `len(result) >= 3`

| route | returns |
| --- | --- |
| 0 | "AUTO_APPROVE" |
| 1 | "SETTLEMENT" |
| 2 | "MANUAL_REVIEW" |
| 3 | "QUARANTINE" |
| 4 | "DLQ" |

### `compute_fee_bps(tier: int, cross_border: bool) -> int`
Computes the processing fee in basis points from customer tier (`standard = 290`, `premium = 220`,
`vip = 150`) plus a `100` bps cross-border surcharge.
- Returns `150 <= result <= 390`
- When `cross_border`, returns `result >= 250`
- When `tier == 2 and not cross_border`, returns `result == 150`
- When `tier == 0 and cross_border`, returns `result == 390`

| tier | cross_border | returns |
| --- | --- | --- |
| 0 | false | 290 |
| 0 | true | 390 |
| 1 | false | 220 |
| 1 | true | 320 |
| 2 | false | 150 |
| 2 | true | 250 |

### `compute_fee_cents(amount_cents: int, fee_bps: int) -> int`
Computes ceiling-rounded processing fee `(amount_cents * fee_bps + 9999) / 10000` in cents,
proved overflow-free and bounded within `0..=amount_cents`.
- Given `0 <= amount_cents <= 1000000000 and 0 <= fee_bps <= 1000`
- Returns `0 <= result <= amount_cents`
- When `amount_cents == 0 or fee_bps == 0`, returns `result == 0`
- When `amount_cents > 0 and fee_bps > 0`, returns `result >= 1`

| amount_cents | fee_bps | returns |
| --- | --- | --- |
| 0 | 290 | 0 |
| 10000 | 0 | 0 |
| 1 | 150 | 1 |
| 10000 | 290 | 290 |
| 250000 | 150 | 3750 |
| 1000000000 | 390 | 39000000 |

### `compute_net_cents(amount_cents: int, fee_cents: int) -> int`
Computes merchant settlement amount `amount_cents - fee_cents`, proving strict conservation of
money (`result + fee_cents == amount_cents`).
- Given `0 <= fee_cents <= amount_cents and amount_cents <= 1000000000`
- Returns `0 <= result <= amount_cents and result + fee_cents == amount_cents`

| amount_cents | fee_cents | returns |
| --- | --- | --- |
| 10000 | 290 | 9710 |
| 250000 | 3750 | 246250 |
| 0 | 0 | 0 |

### `evaluate_route(amount_cents: int, risk_score: int, tier: int, sanctioned: bool, cel_escalate: bool) -> int`
Runs the multi-cycle NRules-style `ext/rules/core` forward-chaining working memory (`FactMemory`)
and priority-dominant agenda (`rule_guard`, `rule_escalate`, `rule_allow`, `agenda_merge`,
`agenda_resolve`) over payment attributes and optional dynamic CEL escalation (`cel_escalate`),
returning a canonical route `0..=4`. Z3 mathematically proves total routing, DLQ rejection of
invalid inputs, sanctions & fraud-score (`>= 80`) dominance, high-value (`>= 1,000,000`) and
medium-risk (`>= 50`) protection, and CEL escalation monotonicity directly through `ext/rules/core`.
- Returns `0 <= result <= 4`
- When `amount_cents <= 0 or amount_cents > 1000000000 or risk_score < 0 or risk_score > 100`, returns `result == 4`
- When `1 <= amount_cents <= 1000000000 and 0 <= risk_score <= 100 and sanctioned`, returns `result == 3`
- When `1 <= amount_cents <= 1000000000 and 80 <= risk_score <= 100`, returns `result == 3`
- When `amount_cents >= 1000000`, returns `result != 0`
- When `risk_score >= 50`, returns `result != 0`
- When `cel_escalate`, returns `result != 0`
- When `1 <= amount_cents <= 100000 and 0 <= risk_score < 50 and not sanctioned and not cel_escalate`, returns `result == 0`

| amount_cents | risk_score | tier | sanctioned | cel_escalate | returns |
| --- | --- | --- | --- | --- | --- |
| 25000 | 12 | 0 | false | false | 0 |
| 350000 | 15 | 2 | false | false | 0 |
| 350000 | 15 | 0 | false | false | 1 |
| 2500000 | 10 | 2 | false | false | 2 |
| 5000 | 5 | 2 | true | false | 3 |
| 5000 | 85 | 2 | false | false | 3 |
| 25000 | 10 | 0 | false | true | 2 |
| -500 | 10 | 0 | false | false | 4 |
| 5000 | 120 | 0 | false | false | 4 |

### `evaluate_event_json(raw_json: bytes, cel_rule: bytes) -> RuleDecision`
Validates and parses a JSON payment event (`event_id`, `account_id`, `amount_cents`, `currency`,
`country`, `risk_score`, `tier`, `sanctioned`), evaluates optional dynamic CEL escalation rule
`cel_rule` (failing closed to escalation if a non-empty CEL rule errors), runs the Z3-proved
routing and fee engine, and emits an enriched RFC 8259 JSON payload ready to publish to
`result.dest_topic`.
- Returns `0 <= result.route <= 4 and result.fee_cents >= 0 and result.net_cents >= 0 and len(result.dest_topic) >= 12 and len(result.out_json) >= 2 and (not result.valid or (result.amount_cents >= 1 and result.amount_cents <= 1000000000 and result.fee_cents + result.net_cents == result.amount_cents)) and (result.valid or (result.route == 4 and result.fee_cents == 0 and result.net_cents == 0))`
