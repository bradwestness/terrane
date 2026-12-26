# ext/rules

Pure-Terrane, Z3-verified **NRules-style forward-chaining production rules engine** (`Only: alloc`)
built on pre-compiled `CEL1` AST predicates (`std/cel/ast`, `ext/cel/eval`) and RFC 8259 JSON
facts (`std/json`).

Provides:
- **`ext/rules/core`:** **Compile-time Z3-verifiable NRules-style production rules core** — typed
  8-slot forward-chaining `FactMemory` (`wm_empty`, `wm_assert`, `wm_retract`, `wm_has`),
  Z3-transparent `RuleActivation` combinators (`rule_guard`, `rule_escalate`, `rule_allow`),
  exact priority-dominant agenda merge & resolution (`agenda_merge`, `agenda_resolve`),
  compile-time conflict detection (`agenda_has_conflict`), and RFC 8259 firing audit traces
  (`RuleAudit`).
- **`ext/rules/ruleset`:** Bounded, priority-ordered dynamic rule repository (`RuleSet`, up to `64`
  rules) that compiles each CEL condition once into a flat `CEL1` AST slab and proves strict
  precedence dominance (`HARD_GUARD > ESCALATE > ALLOW > DEFAULT`) via `resolve_precedence`.
- **`ext/rules/session`:** Dynamic runtime Working Memory & Agenda engine (`RuleSession`) for
  hot-swappable CEL rules over JSON facts with working-memory tag & derived-fact forward chaining,
  strict `no_loop` tracking, Z3-proved termination, and full RFC 8259 firing audit traces.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
