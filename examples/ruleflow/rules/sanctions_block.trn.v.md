# examples/ruleflow/rules/sanctions_block

Hard compliance guard (`KIND_HARD_GUARD = 0`, priority `1000`): blocks any sanctioned account and
routes to `payments.quarantine` (`action = 3`) regardless of tier, amount, or dynamic CEL policies.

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

### `evaluate(sanctioned: bool) -> ext/rules/core::RuleActivation`
Fires whenever `sanctioned` is `true`, producing a `KIND_HARD_GUARD` (`0`) activation at priority
`1000` routing to `ROUTE_FRAUD_QUARANTINE` (`3`, `"payments.quarantine"`).
- Returns `result.fired == sanctioned and result.kind == 0 and result.priority == 1000 and result.action == 3`
