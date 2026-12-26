# examples/ruleflow/rules/cel_policy_escalate

Dynamic policy escalation rule (`KIND_ESCALATE = 1`, priority `400`): wraps an optional runtime
`ext/cel` policy result inside a monotonic escalation slot so dynamic ops/tenant policies can
escalate payments to `payments.review` (`action = 2`) without ever bypassing hard guards.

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

### `evaluate(cel_escalate: bool, cel_err: bool) -> ext/rules/core::RuleActivation`
Fires whenever `cel_escalate` is `true`, producing a `KIND_ESCALATE` (`1`) activation at priority
`400` routing to `ROUTE_MANUAL_REVIEW` (`2`, `"payments.review"`).
- Returns `result.fired == cel_escalate and result.kind == 1 and result.priority == 400 and result.action == 2`
