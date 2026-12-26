# ext/rules/ruleset

Pure, zero-I/O (`Only: alloc`) pre-compiled production rule repository (`RuleSet`) and Z3-verified
precedence lattice (`resolve_precedence`). Every rule's CEL `When` predicate is parsed and
compiled once into a flat `CEL1` AST slab at registration time so runtime session evaluation skips
re-parsing.

## Constants
- `RULE_HARD_GUARD = 0`
- `RULE_DERIVE = 1`
- `RULE_ESCALATE = 2`
- `RULE_ALLOW = 3`
- `RULE_DEFAULT = 4`
- `RULE_INVALID = 5`
- `RHS_DECIDE = 0`
- `RHS_ASSERT_TAG = 1`
- `RHS_INSERT_FACT = 2`
- `RHS_RETRACT_FACT = 3`
- `RHS_DECIDE_HALT = 4`
- `MAX_RULES = 64`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `RuleSet`: `0 <= count <= 64 and len(kinds) == 64 and len(priorities) == 64 and len(actions) == 64 and len(rhs_ops) == 64 and len(flags) == 64 and len(spans) == 640 and 0 <= blob_len <= len(blob)`

## Guidance
- Pre-compiled NRules-style rule repository (`ruleset_new`, `ruleset_add_guard`, `ruleset_add_derive_tag`, `ruleset_add_derive_fact`, `ruleset_add_retract`, `ruleset_add_escalate`, `ruleset_add_allow`). Compile your `RuleSet` once at startup and pass it to `ext/rules/session::session_fire` across events.

## Behavior

### `resolve_precedence(valid_input: bool, guard_hit: bool, guard_action: int, escalate_hit: bool, escalate_action: int, allow_hit: bool, allow_action: int, default_action: int, invalid_action: int) -> int`
Pure Z3-verified precedence lattice resolving a final action code across `INVALID`,
`RULE_HARD_GUARD`, `RULE_ESCALATE`, `RULE_ALLOW`, and `RULE_DEFAULT`. Proves mathematically that
invalid input always yields `invalid_action`, hard guards dominate escalations and allow rules,
and escalations dominate allow rules.
- When `not valid_input`, returns `result == invalid_action`
- When `valid_input and guard_hit`, returns `result == guard_action`
- When `valid_input and not guard_hit and escalate_hit`, returns `result == escalate_action`
- When `valid_input and not guard_hit and not escalate_hit and allow_hit`, returns `result == allow_action`
- When `valid_input and not guard_hit and not escalate_hit and not allow_hit`, returns `result == default_action`

| valid_input | guard_hit | guard_action | escalate_hit | escalate_action | allow_hit | allow_action | default_action | invalid_action | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| false | true | 3 | true | 2 | true | 0 | 1 | 4 | 4 |
| true | true | 3 | true | 2 | true | 0 | 1 | 4 | 3 |
| true | false | 3 | true | 2 | true | 0 | 1 | 4 | 2 |
| true | false | 3 | false | 2 | true | 0 | 1 | 4 | 0 |
| true | false | 3 | false | 2 | false | 0 | 1 | 4 | 1 |

### `ruleset_new() -> RuleSet`
Allocates an empty `RuleSet` capable of holding up to `MAX_RULES` (`64`) pre-compiled CEL rules.
- Returns `result.count == 0`

### `ruleset_count(rs: RuleSet) -> int`
Returns the number of rules currently registered in `rs`.
- Returns `0 <= result <= 64 and result == rs.count`

### `ruleset_add_guard(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes, action: int, target: bytes, reason: bytes) -> int`
Registers a highest-precedence `RULE_HARD_GUARD` rule (`RHS_DECIDE_HALT`, `fail_closed = true`)
that matches facts of `match_type` (or `"*"` for any type). Pre-compiles `when_cel` into `CEL1`
and returns the assigned rule index (`0..=63`), or `-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_add_derive_tag(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes, tag: bytes, fail_closed: bool) -> int`
Registers a forward-chaining `RULE_DERIVE` rule (`RHS_ASSERT_TAG`) that asserts working-memory tag
`tag` (exposed under `_tags.<tag>` to downstream rules) when `when_cel` matches, returning the
assigned rule index (`0..=63`) or `-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_add_derive_fact(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes, derived_type: bytes, derived_json: bytes) -> int`
Registers a forward-chaining `RULE_DERIVE` rule (`RHS_INSERT_FACT`) that inserts a new JSON fact
`(derived_type, derived_json)` into working memory when `when_cel` matches, returning the
assigned rule index (`0..=63`) or `-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_add_retract(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes) -> int`
Registers a forward-chaining `RULE_DERIVE` rule (`RHS_RETRACT_FACT`) that retracts the matching
fact from working memory when `when_cel` matches, returning the assigned rule index (`0..=63`) or
`-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_add_escalate(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes, action: int, target: bytes, reason: bytes) -> int`
Registers a `RULE_ESCALATE` rule (`RHS_DECIDE`, `fail_closed = true`) that escalates to
`(action, target, reason)` and dominates `RULE_ALLOW` rules while never overriding
`RULE_HARD_GUARD`, returning the assigned rule index (`0..=63`) or `-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_add_allow(rs: RuleSet, id: bytes, match_type: bytes, priority: int, when_cel: bytes, action: int, target: bytes, reason: bytes) -> int`
Registers a `RULE_ALLOW` rule (`RHS_DECIDE`, `fail_closed = false`) that routes to
`(action, target, reason)` only when no `RULE_HARD_GUARD` or `RULE_ESCALATE` rule matched,
returning the assigned rule index (`0..=63`) or `-1` if full.
- When `old(rs.count) == 64`, returns `result == -1`
- Returns `-1 <= result <= 63 and rs.count <= 64`

### `ruleset_rule_cel_valid(rs: RuleSet, idx: int) -> bool`
Returns `true` iff rule `idx` compiled to a valid `CEL1` AST at registration time.
- When `idx < 0 or idx >= rs.count`, returns `not result`
- Unchecked: `bitflag accessor on RuleSet.flags; covered by ext/rules/tests/rules_suite`

### `ruleset_rule_kind(rs: RuleSet, idx: int) -> int`
Returns the rule kind (`0..=3`) for rule `idx`, or `-1` if `idx` is out of range.
- When `idx < 0 or idx >= rs.count`, returns `result == -1`
- Returns `-1 <= result <= 3`

### `ruleset_rule_priority(rs: RuleSet, idx: int) -> int`
Returns the priority/salience for rule `idx`, or `0` if out of range.
- Returns `0 <= result <= 1000`
- Unchecked: `trivial table lookup on RuleSet.priorities; covered by ext/rules/tests/rules_suite`

### `ruleset_rule_action(rs: RuleSet, idx: int) -> int`
Returns the configured action code for rule `idx`, or `0` if out of range.
- Unchecked: `trivial table lookup on RuleSet.actions; covered by ext/rules/tests/rules_suite`

### `ruleset_rule_rhs_op(rs: RuleSet, idx: int) -> int`
Returns the RHS operation code (`0..=4`) for rule `idx`, or `0` if out of range.
- Returns `0 <= result <= 4`
- Unchecked: `trivial table lookup on RuleSet.rhs_ops; covered by ext/rules/tests/rules_suite`

### `ruleset_rule_fail_closed(rs: RuleSet, idx: int) -> bool`
Returns `true` iff rule `idx` is configured to fail closed when its CEL expression errors.
- When `idx < 0 or idx >= rs.count`, returns `not result`
- Unchecked: `bitflag accessor on RuleSet.flags; covered by ext/rules/tests/rules_suite`

### `ruleset_rule_str(rs: RuleSet, idx: int, slot: int) -> bytes`
Returns the `slot`-th byte slice (`0 = id`, `1 = match_type`, `2 = target`, `3 = reason`,
`4 = compiled CEL1 AST`) for rule `idx`, or `""` if out of range.
- When `idx < 0 or idx >= rs.count or slot < 0 or slot > 4`, returns `len(result) == 0`
- Unchecked: `table slice lookup on RuleSet.blob; covered by ext/rules/tests/rules_suite`
