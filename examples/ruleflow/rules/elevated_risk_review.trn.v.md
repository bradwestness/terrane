# examples/ruleflow/rules/elevated_risk_review

Escalation rule (`KIND_ESCALATE = 1`, priority `450`): payments with elevated fraud risk
(`risk_score >= 50`) route to `payments.review` (`action = 2`) rather than auto-approving.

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
Fires whenever `risk_score >= 50`, producing a `KIND_ESCALATE` (`1`) activation at priority `450`
routing to `ROUTE_MANUAL_REVIEW` (`2`, `"payments.review"`).
- Returns `result.fired == (risk_score >= 50) and result.kind == 1 and result.priority == 450 and result.action == 2`
