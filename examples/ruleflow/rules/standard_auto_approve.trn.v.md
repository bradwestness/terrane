# examples/ruleflow/rules/standard_auto_approve

Allow rule (`KIND_ALLOW = 2`, priority `200`): clean payments up to `$1,000`
(`amount_cents <= 100000`) auto-approve to `payments.approved` (`action = 0`) when no hard guard
or escalation rule fires.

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
Fires whenever `amount_cents <= 100000`, producing a `KIND_ALLOW` (`2`) activation at priority
`200` routing to `ROUTE_AUTO_APPROVE` (`0`, `"payments.approved"`).
- Returns `result.fired == (amount_cents <= 100000) and result.kind == 2 and result.priority == 200 and result.action == 0`
