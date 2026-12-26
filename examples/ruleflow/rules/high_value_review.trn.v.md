# examples/ruleflow/rules/high_value_review

Escalation rule (`KIND_ESCALATE = 1`, priority `500`): any payment of `$10,000` or more
(`amount_cents >= 1000000`) routes to `payments.review` (`action = 2`) and can never auto-approve.

## Permissions
- Only: `alloc`

## Dependencies
- `ext/rules` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `evaluate(amount_cents: int) -> ext/rules/core::RuleActivation`
Fires whenever `amount_cents >= 1000000`, producing a `KIND_ESCALATE` (`1`) activation at priority
`500` routing to `ROUTE_MANUAL_REVIEW` (`2`, `"payments.review"`).
- Returns `result.fired == (amount_cents >= 1000000) and result.kind == 1 and result.priority == 500 and result.action == 2`
