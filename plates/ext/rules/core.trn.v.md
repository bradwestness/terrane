# ext/rules/core

**Z3-Verifiable NRules-Style Production Rules Engine Core** (`Only: alloc`).

Unlike opaque string-based rule engines where an SMT solver cannot inspect business logic, every
primitive in `ext/rules/core` exposes **exact algebraic Z3 contracts**:
- **`FactMemory` (8-slot typed forward-chaining working memory):** Assert (`wm_assert`) and retract
  (`wm_retract`) derived facts across multiple inference cycles (`wm_has`, `wm_has_any`,
  `wm_has_all`). Every transition is pure propositional logic in Z3 so downstream rules can prove
  end-to-end properties across chained derivations.
- **`RuleActivation` & Priority-Dominant Agenda (`rule_guard`, `rule_escalate`, `rule_allow`,
  `agenda_merge`, `agenda_resolve`):** Composes typed rules with strict dominance
  (`RULE_HARD_GUARD > RULE_ESCALATE > RULE_ALLOW > RULE_DEFAULT`) and priority tie-breaking
  (`0..=1000`), while letting Z3 mathematically verify domain invariants (sanctions dominance,
  threshold protection, exhaustiveness, and `not agenda_has_conflict(...)` non-contradiction)
  across **all** 64-bit inputs at compile time.
- **`RuleAudit`:** Emits a structured RFC 8259 JSON firing trace (`audit_json`) recording every
  derived fact, fired rule, and winning decision for observability and compliance logs.

## Constants
- `KIND_HARD_GUARD = 0`
- `KIND_ESCALATE = 1`
- `KIND_ALLOW = 2`
- `KIND_DEFAULT = 3`
- `KIND_INVALID = 4`
- `FACT_SLOTS = 8`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Preferred Z3-verifiable rules engine for Terrane business logic: declare typed `FactMemory` derivations (`wm_empty`, `wm_assert`, `wm_retract`, `wm_has`) and typed rules (`rule_guard`, `rule_escalate`, `rule_allow`), compose them with `agenda_merge` / `agenda_resolve`, check `not agenda_has_conflict(...)` in your `.trn.v.md` contracts, and record explainable traces via `RuleAudit`.

## Behavior

### `wm_empty() -> FactMemory`
Returns an empty 8-slot `FactMemory` with all derived fact slots cleared (`false`).
- Returns `not result.f0 and not result.f1 and not result.f2 and not result.f3 and not result.f4 and not result.f5 and not result.f6 and not result.f7`

### `wm_has(wm: FactMemory, slot: int) -> bool`
Queries whether derived fact slot `slot` (`0..=7`) is currently asserted in `wm` (returns `false`
if `slot` is out of range).
- When `slot == 0`, returns `result == wm.f0`
- When `slot == 1`, returns `result == wm.f1`
- When `slot == 2`, returns `result == wm.f2`
- When `slot == 3`, returns `result == wm.f3`
- When `slot == 4`, returns `result == wm.f4`
- When `slot == 5`, returns `result == wm.f5`
- When `slot == 6`, returns `result == wm.f6`
- When `slot == 7`, returns `result == wm.f7`
- When `slot < 0 or slot > 7`, returns `not result`

### `wm_assert(wm: FactMemory, slot: int, cond: bool) -> FactMemory`
Forward-chaining working-memory assertion: sets slot `slot` (`0..=7`) to `true` iff `cond` is
`true` (monotonic OR with existing value), leaving all other slots unchanged.
- Returns `(result.f0 == (wm.f0 or (slot == 0 and cond))) and (result.f1 == (wm.f1 or (slot == 1 and cond))) and (result.f2 == (wm.f2 or (slot == 2 and cond))) and (result.f3 == (wm.f3 or (slot == 3 and cond))) and (result.f4 == (wm.f4 or (slot == 4 and cond))) and (result.f5 == (wm.f5 or (slot == 5 and cond))) and (result.f6 == (wm.f6 or (slot == 6 and cond))) and (result.f7 == (wm.f7 or (slot == 7 and cond)))`

### `wm_retract(wm: FactMemory, slot: int, cond: bool) -> FactMemory`
Working-memory retraction: clears slot `slot` (`0..=7`) iff `cond` is `true`, leaving all other
slots unchanged.
- Returns `(result.f0 == (wm.f0 and not (slot == 0 and cond))) and (result.f1 == (wm.f1 and not (slot == 1 and cond))) and (result.f2 == (wm.f2 and not (slot == 2 and cond))) and (result.f3 == (wm.f3 and not (slot == 3 and cond))) and (result.f4 == (wm.f4 and not (slot == 4 and cond))) and (result.f5 == (wm.f5 and not (slot == 5 and cond))) and (result.f6 == (wm.f6 and not (slot == 6 and cond))) and (result.f7 == (wm.f7 and not (slot == 7 and cond)))`

### `rule_guard(rule_id: bytes, priority: int, cond: bool, action: int, target: bytes, reason: bytes) -> RuleActivation`
Constructs a Z3-transparent `KIND_HARD_GUARD` (`0`) rule activation with clamped priority
`0..=1000`.
- Returns `result.fired == cond and result.kind == 0 and result.action == action and 0 <= result.priority <= 1000 and (priority < 0 or priority > 1000 or result.priority == priority)`

### `rule_escalate(rule_id: bytes, priority: int, cond: bool, action: int, target: bytes, reason: bytes) -> RuleActivation`
Constructs a Z3-transparent `KIND_ESCALATE` (`1`) rule activation with clamped priority `0..=1000`.
- Returns `result.fired == cond and result.kind == 1 and result.action == action and 0 <= result.priority <= 1000 and (priority < 0 or priority > 1000 or result.priority == priority)`

### `rule_allow(rule_id: bytes, priority: int, cond: bool, action: int, target: bytes, reason: bytes) -> RuleActivation`
Constructs a Z3-transparent `KIND_ALLOW` (`2`) rule activation with clamped priority `0..=1000`.
- Returns `result.fired == cond and result.kind == 2 and result.action == action and 0 <= result.priority <= 1000 and (priority < 0 or priority > 1000 or result.priority == priority)`

### `agenda_merge(a: RuleActivation, b: RuleActivation) -> RuleActivation`
Exact Z3-transparent agenda dominance merge: selects the winning rule activation by
`(fired = true, kind asc, priority desc, left-bias on tie)`. Proves that `KIND_HARD_GUARD` always
dominates `KIND_ESCALATE` and `KIND_ALLOW`, and `KIND_ESCALATE` always dominates `KIND_ALLOW`.
- Returns `result.fired == (a.fired or b.fired) and (not (a.fired and not b.fired) or (result.kind == a.kind and result.priority == a.priority and result.action == a.action)) and (not (not a.fired and b.fired) or (result.kind == b.kind and result.priority == b.priority and result.action == b.action)) and (not (a.fired and b.fired and (a.kind < b.kind or (a.kind == b.kind and a.priority >= b.priority))) or (result.kind == a.kind and result.priority == a.priority and result.action == a.action)) and (not (a.fired and b.fired and (b.kind < a.kind or (b.kind == a.kind and b.priority > a.priority))) or (result.kind == b.kind and result.priority == b.priority and result.action == b.action))`

### `agenda_has_conflict(a: RuleActivation, b: RuleActivation) -> bool`
Returns `true` iff both `a` and `b` fired at the exact same dominance tier (`kind`) and `priority`
with conflicting `action` codes. Use `not agenda_has_conflict(r1, r2)` in specs to prove rule
sets conflict-free via Z3.
- Returns `result == (a.fired and b.fired and a.kind == b.kind and a.priority == b.priority and a.action != b.action)`

### `agenda_resolve(winner: RuleActivation, valid_input: bool, default_action: int, invalid_action: int) -> int`
Resolves the final canonical action code from an agenda `winner`, mapping invalid input to
`invalid_action`, fired winners to `winner.action`, and unfired agendas to `default_action`.
- When `not valid_input`, returns `result == invalid_action`
- When `valid_input and winner.fired`, returns `result == winner.action`
- When `valid_input and not winner.fired`, returns `result == default_action`

### `audit_new() -> RuleAudit`
Creates a fresh RFC 8259 rule-firing audit recorder (`facts_derived == 0`, `rules_fired == 0`).
- Returns `result.facts_derived == 0 and result.rules_fired == 0`

### `audit_record_fact(aud: RuleAudit, rule_id: bytes, fact_name: bytes, asserted: bool) -> unit`
Appends a forward-chained fact derivation step to `aud` iff `asserted` is `true`.
- Returns `aud.facts_derived >= old(aud.facts_derived) and aud.rules_fired == old(aud.rules_fired)`

### `audit_record_rule(aud: RuleAudit, act: RuleActivation) -> unit`
Appends a fired rule activation step to `aud` iff `act.fired` is `true`.
- Returns `aud.rules_fired >= old(aud.rules_fired) and aud.facts_derived == old(aud.facts_derived)`

### `audit_finish(aud: RuleAudit, winner: RuleActivation, valid_input: bool, default_target: bytes, invalid_target: bytes) -> bytes`
Finalizes `aud` and returns a valid RFC 8259 JSON audit trace documenting all derived facts, fired
rules, and the resolved winning rule and target.
- Returns `len(result) >= 2`
