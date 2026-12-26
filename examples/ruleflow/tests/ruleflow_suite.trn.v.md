# examples/ruleflow/tests/ruleflow_suite

Deterministic unit and invariant tests for `examples/ruleflow/engine`, exercising every routing
priority rule (sanctions dominance over VIP, high-risk fraud quarantine, high-value protection,
dynamic CEL escalation monotonicity, fail-closed CEL syntax errors), tiered cross-border fee math,
conservation of money (`fee_cents + net_cents == amount_cents`), and RFC 8259 output JSON
transformation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)
- `ext/rules` (allow: `alloc`)
- `examples/ruleflow/rules` (allow: `alloc`)
- `examples/ruleflow` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_routing_priority_and_sanctions_dominance() -> bool`
Verifies total routing across all 5 canonical routes, including sanctions and high-risk dominance
over VIP accounts and dynamic CEL monotonicity (CEL can escalate clean traffic, never downgrade
quarantine or DLQ).

### `test_fee_schedule_and_money_conservation() -> bool`
Verifies domestic and cross-border tiered fee schedules (`150..=390` bps), minimum 1-cent fee on
small positive amounts, maximum `$10M` ceiling without overflow, and exact conservation
`fee_cents + net_cents == amount_cents`.

### `test_event_json_transform_and_cel_fail_closed() -> bool`
Verifies end-to-end `evaluate_event_json` parsing, dynamic `ext/cel` escalation, fail-closed
behavior on invalid CEL expressions, DLQ handling of malformed JSON or negative amounts, and
RFC 8259 validity of emitted enriched JSON payloads.
