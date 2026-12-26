# examples/ruleflow/rules/fraud_score_block

Hard fraud guard (`KIND_HARD_GUARD = 0`, priority `900`): quarantines any payment with
`risk_score >= 80` to `payments.quarantine` (`action = 3`).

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

### `evaluate(risk_score: int) -> ext/rules/core::RuleActivation`
Fires whenever `risk_score >= 80`, producing a `KIND_HARD_GUARD` (`0`) activation at priority
`900` routing to `ROUTE_FRAUD_QUARANTINE` (`3`, `"payments.quarantine"`).
- Returns `result.fired == (risk_score >= 80) and result.kind == 0 and result.priority == 900 and result.action == 3`
