# orderhub/core

Pure, Z3-verified B2B wholesale pricing, money-conservation, and deterministic order-routing rules
core (`Only: alloc` — zero `net`, `fs`, `io`, `clock`, or `rng`).

## Constants
- `ROUTE_FULFILL = 0`
- `ROUTE_OPS_REVIEW = 1`
- `ROUTE_CREDIT_HOLD = 2`
- `ROUTE_DLQ = 3`
- `ROUTE_UNDECIDED = 4`
- `BULK_REVIEW_CENTS = 2500000`
- `HIGH_RISK_HOLD = 75`
- `AUTO_APPROVE_MAX_RISK = 25`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 30
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `discount_bps_for_qty(qty: int) -> int`
Returns the tiered wholesale volume discount in basis points (`0..=1500`): `0` for `< 10` units,
`500` (5%) for `10..=49`, `1000` (10%) for `50..=199`, and `1500` (15%) for `>= 200`.
- Given `0 <= qty <= 1000000`
- Returns `0 <= result <= 1500`

| qty | returns |
| --- | --- |
| 1 | 0 |
| 10 | 500 |
| 50 | 1000 |
| 250 | 1500 |

### `compute_order_total(subtotal_cents: int, qty: int, tax_bps: int) -> int`
Computes the overflow-safe net B2B invoice total (`subtotal - discount + tax`) in cents.
- Given `0 <= subtotal_cents <= 100000000 and 0 <= qty <= 1000000 and 0 <= tax_bps <= 2500`
- Returns `0 <= result <= 125000000`

| subtotal_cents | qty | tax_bps | returns |
| --- | --- | --- | --- |
| 100000 | 5 | 800 | 108000 |
| 100000 | 20 | 1000 | 104500 |
| 100000 | 100 | 0 | 90000 |
| 100000 | 200 | 1000 | 93500 |

### `compute_discount_cents(subtotal_cents: int, qty: int) -> int`
Computes the volume discount in cents (`floor(subtotal_cents * discount_bps_for_qty(qty) / 10000)`),
proved bounded `0 <= result <= subtotal_cents` with zero overflow.
- Given `0 <= subtotal_cents <= 100000000 and 0 <= qty <= 1000000`
- Returns `0 <= result <= subtotal_cents`

| subtotal_cents | qty | returns |
| --- | --- | --- |
| 100000 | 5 | 0 |
| 100000 | 20 | 5000 |
| 100000 | 100 | 10000 |
| 100000 | 200 | 15000 |

### `evaluate_order_rule(amount_cents: int, credit_limit_cents: int, risk_score: int, buyer_blocked: bool, in_stock: bool, has_rush_note: bool) -> int`
Deterministic fast-path B2B order gate proved by Z3: invalid amounts (`<= 0`) route to `ROUTE_DLQ` (`3`); blocked buyers, `risk_score >= 75`, or orders exceeding `credit_limit_cents` always route to `ROUTE_CREDIT_HOLD` (`2`); bulk orders (`>= $25,000`) or backordered items never auto-fulfill and route to `ROUTE_OPS_REVIEW` (`1`); clean in-stock orders (`risk_score < 25` without rush note) auto-route to `ROUTE_FULFILL` (`0`) with zero decision-model calls; borderline orders return `ROUTE_UNDECIDED` (`4`) to invoke the hybrid probabilistic decision valve.

- Given `-100000000 <= amount_cents <= 100000000 and -100000000 <= credit_limit_cents <= 100000000 and 0 <= risk_score <= 100`
- Returns `0 <= result <= 4`
- Returns `(amount_cents > 0 and credit_limit_cents >= 0 and (buyer_blocked or risk_score >= 75 or amount_cents > credit_limit_cents)) implies result == 2`
- Returns `(amount_cents >= 2500000 and credit_limit_cents >= amount_cents and not buyer_blocked and risk_score < 75) implies result == 1`
- Returns `(not in_stock and amount_cents > 0 and credit_limit_cents >= amount_cents and not buyer_blocked and risk_score < 75) implies result == 1`

| amount_cents | credit_limit_cents | risk_score | buyer_blocked | in_stock | has_rush_note | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 120000 | 500000 | 10 | false | true | false | 0 |
| 120000 | 500000 | 10 | true | true | false | 2 |
| 600000 | 500000 | 5 | false | true | false | 2 |
| 3000000 | 5000000 | 5 | false | true | false | 1 |
| 120000 | 500000 | 45 | false | true | false | 4 |
| 0 | 500000 | 5 | false | true | false | 3 |

### `route_name(route: int) -> bytes`
Returns the canonical route slug (`"fulfill"`, `"ops_review"`, `"credit_hold"`, `"dlq"`, or `"undecided"`).
- Returns `len(result) >= 3`

| route | returns |
| --- | --- |
| 0 | "fulfill" |
| 1 | "ops_review" |
| 2 | "credit_hold" |
| 3 | "dlq" |
| 4 | "undecided" |

### `parse_order_json(payload: bytes) -> OrderFact`
Parses an inbound B2B wholesale order JSON payload (from HTTP, Kafka EDI, NATS warehouse, or
PostgreSQL ERP jobs) into a typed `OrderFact` struct with safe defaults.
- Unchecked: `RFC 8259 field extraction over std/json/parser; covered by unit tests`

### `format_evaluated_order_json(f: OrderFact, route: int, decision_mode: bytes, source: bytes) -> bytes`
Formats an evaluated B2B order into an enriched RFC 8259 JSON envelope ready for PostgreSQL
persistence, ERP outbox, or Kafka/NATS fulfillment sinks.
- Returns `len(result) >= 2`
- Unchecked: `RFC 8259 JSON serialization via std/json/builder; covered by unit tests`
