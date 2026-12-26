# ext/rules/session

NRules-style **Working Memory & Forward-Chaining Agenda Engine** (`Only: alloc`) over
`ext/rules/ruleset`, `std/json`, and `ext/cel/eval`.

Facts are inserted as `(fact_type, json_doc)` records into a bounded Working Memory (`MAX_FACTS = 64`,
`MAX_TAGS = 32`). Calling `session_fire` runs a deterministic priority-ordered forward-chaining
agenda loop (`RULE_HARD_GUARD` -> `RULE_DERIVE` -> `RULE_ESCALATE` -> `RULE_ALLOW`), injecting
`"_type"` and `"_tags"` into each fact's CEL evaluation context so downstream rules can chain
directly off derived tags (`has(_tags.cross_border)`) and newly inserted facts. Strict `no_loop`
tracking prevents any `(rule, fact)` pair from firing more than once, and Z3 proves bounded
termination, exact firing accounting, and strict guard/escalation dominance.

## Constants
- `MAX_FACTS = 64`
- `MAX_TAGS = 32`
- `DEFAULT_CEL_STEPS = 10000`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `RuleSession`: `0 <= fact_count <= 64 and 0 <= active_facts <= fact_count and 0 <= tag_count <= 32 and len(fact_active) == 64 and len(fact_spans) == 256 and len(tag_spans) == 64 and len(fired_pairs) == 4096 and 0 <= blob_len <= len(blob)`

## Guidance
- Use `session_new` -> `session_insert` -> `session_fire` for multi-fact forward-chaining NRules-style inference, or `eval_single_fact` for one-shot single-event routing with a full RFC 8259 firing audit trace (`result.audit_json`).

## Behavior

### `session_new() -> RuleSession`
Allocates a fresh empty Working Memory session (`fact_count == 0`, `active_facts == 0`,
`tag_count == 0`).
- Returns `result.fact_count == 0 and result.active_facts == 0 and result.tag_count == 0`

### `session_insert(sess: RuleSession, fact_type: bytes, fact_json: bytes) -> int`
Validates `fact_json` as RFC 8259 JSON (must be a JSON object `{...}`), inserts `(fact_type, fact_json)`
into Working Memory, and returns its `fact_id` (`0..=63`), or `-1` if full, invalid JSON, or
empty `fact_type`.
- When `old(sess.fact_count) == 64 or len(fact_type) == 0 or len(fact_json) == 0`, returns `result == -1`
- Returns `-1 <= result <= 63`

### `session_retract(sess: RuleSession, fact_id: int) -> bool`
Retracts an active fact by `fact_id`, decrementing `sess.active_facts`. Returns `false` if
`fact_id` is out of range or already retracted.
- When `fact_id < 0 or fact_id >= old(sess.fact_count)`, returns `not result`
- Unchecked: `stateful working-memory retraction; covered by ext/rules/tests/rules_suite`

### `session_assert_tag(sess: RuleSession, tag: bytes) -> bool`
Idempotently asserts a working-memory tag `tag` (exposed to CEL rules via `_tags.<tag> == true`).
Returns `true` if `tag` is present (newly added or already present), `false` if empty or full.
- When `len(tag) == 0`, returns `not result`
- Returns `sess.tag_count <= 32`
- Unchecked: `stateful tag-table insertion; covered by ext/rules/tests/rules_suite`

### `session_has_tag(sess: RuleSession, tag: bytes) -> bool`
Returns `true` iff `tag` is currently asserted in `sess`'s Working Memory.
- When `len(tag) == 0`, returns `not result`
- Unchecked: `working-memory tag membership query; covered by ext/rules/tests/rules_suite`

### `session_active_facts(sess: RuleSession) -> int`
Returns the number of currently active (non-retracted) facts in Working Memory.
- Returns `0 <= result <= 64 and result == sess.active_facts`

### `session_fire(sess: RuleSession, rs: ext/rules/ruleset::RuleSet, max_fires: int, default_action: int, default_target: bytes, default_reason: bytes) -> FireResult`
Runs the deterministic NRules-style forward-chaining agenda loop over `sess` and `rs` for up to
`max_fires` activations (`0..=256`). Proves bounded termination (`0 <= fired_count <= max_fires`),
exact per-kind accounting (`guard_hits + derive_hits + escalate_hits + allow_hits == fired_count`),
hard-guard dominance (`guard_hits > 0 => winning_kind == 0`), escalation dominance over allow
(`guard_hits == 0 and escalate_hits > 0 => winning_kind == 2`), and emits a complete RFC 8259
firing trace in `result.audit_json`.
- Given `0 <= max_fires <= 256`
- Returns `result.valid_json and 0 <= result.fired_count <= max_fires and 0 <= result.winning_kind <= 5 and result.guard_hits >= 0 and result.derive_hits >= 0 and result.escalate_hits >= 0 and result.allow_hits >= 0 and result.guard_hits + result.derive_hits + result.escalate_hits + result.allow_hits == result.fired_count and (result.guard_hits == 0 or result.winning_kind == 0) and (result.guard_hits != 0 or result.escalate_hits == 0 or result.winning_kind == 2) and len(result.audit_json) >= 2`

### `eval_single_fact(rs: ext/rules/ruleset::RuleSet, fact_type: bytes, raw_json: bytes, default_action: int, default_target: bytes, default_reason: bytes, invalid_action: int, invalid_target: bytes) -> FireResult`
Convenience one-shot entry point: validates and inserts `(fact_type, raw_json)` into a fresh
`RuleSession` (returning `winning_kind == 5`, `winning_action == invalid_action` on malformed JSON),
fires up to `64` forward-chaining activations, and returns the resolved `FireResult` and
`audit_json`.
- Returns `0 <= result.winning_kind <= 5 and 0 <= result.fired_count <= 64 and len(result.audit_json) >= 2 and (result.valid_json or (result.winning_kind == 5 and result.winning_action == invalid_action and result.fired_count == 0))`
