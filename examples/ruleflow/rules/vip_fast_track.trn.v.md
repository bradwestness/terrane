# examples/ruleflow/rules/vip_fast_track

Allow rule (`KIND_ALLOW = 2`, priority `150`): VIP accounts (`tier == 2`) with clean payments up
to `$5,000` (`amount_cents <= 500000`) fast-track to `payments.approved` (`action = 0`) when no
hard guard or escalation rule fires.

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

### `evaluate(amount_cents: int, tier: int) -> ext/rules/core::RuleActivation`
Fires whenever `tier == 2 and amount_cents <= 500000`, producing a `KIND_ALLOW` (`2`) activation
at priority `150` routing to `ROUTE_AUTO_APPROVE` (`0`, `"payments.approved"`).
- Returns `result.fired == (tier == 2 and amount_cents <= 500000) and result.kind == 2 and result.priority == 150 and result.action == 0`
