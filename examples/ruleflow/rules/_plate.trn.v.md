# examples/ruleflow/rules

Individual Z3-verified payment routing rules for **RuleFlow** (`examples/ruleflow`), quarantined
under a strict `Only: alloc` capability ceiling (zero `net`, `fs`, `io`, `clock`, or `rng`).

Each business rule lives in its own focused `.trn.v.md` spec returning an
`ext/rules/core::RuleActivation` with exact algebraic Z3 postconditions (`fired`, `kind`,
`priority`, `action`). `examples/ruleflow/engine` composes all 7 rule specs through
`ext/rules/core::agenda_merge`, allowing Z3 to prove cross-file system invariants (sanctions
dominance, high-value protection, CEL monotonicity, and conflict freedom) automatically.

## Permissions
- Only: `alloc`

## Dependencies
- `ext/rules` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
