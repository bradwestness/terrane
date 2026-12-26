# ext/rules/tests/rules_suite

Unit and forward-chaining invariant tests for `ext/rules/{ruleset,session}`, covering pre-compiled
`CEL1` rule registration, `resolve_precedence` dominance, multi-stage working-memory forward
chaining (`RULE_DERIVE` asserting `_tags` and inserting derived facts that activate downstream
`RULE_ESCALATE`/`RULE_ALLOW` rules), fact retraction, `no_loop` termination, fail-closed CEL
syntax errors on guards/escalations, malformed JSON rejection, and RFC 8259 `audit_json` traces.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/rules` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_ruleset_precompile_and_precedence_dominance() -> bool`
Verifies `ruleset_new`, `ruleset_add_*`, `CEL1` compilation status (`ruleset_rule_cel_valid`),
and `resolve_precedence` across all dominance tiers.

### `test_forward_chaining_tags_derived_facts_and_retract() -> bool`
Verifies NRules-style multi-cycle forward chaining: `RULE_DERIVE` asserts `_tags` and inserts a
derived `"compliance_alert"` fact into working memory, activating downstream `RULE_ESCALATE` rules
on the next cycle, while `RHS_RETRACT_FACT` retracts matched facts and `no_loop` prevents repeat
firing.

### `test_guard_dominance_fail_closed_cel_and_audit_json() -> bool`
Verifies that `RULE_HARD_GUARD` dominates `RULE_ESCALATE` and `RULE_ALLOW`, invalid CEL on a
fail-closed escalation rule fires safely rather than bypassing, malformed JSON fails closed to
`RULE_INVALID`, and `result.audit_json` is valid RFC 8259 JSON.

### `test_z3_verifiable_core_fact_memory_agenda_and_conflict() -> bool`
Verifies `ext/rules/core`'s Z3-transparent `FactMemory` (`wm_empty`, `wm_assert`, `wm_retract`,
`wm_has`), `rule_{guard,escalate,allow}`, `agenda_merge`, `agenda_has_conflict`, `agenda_resolve`,
and `RuleAudit` RFC 8259 JSON trace output.
