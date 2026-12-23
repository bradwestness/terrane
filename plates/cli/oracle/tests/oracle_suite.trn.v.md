# cli/oracle/tests/oracle_suite

Unit tests for `cli/oracle/grammar` (GBNF/EBNF output) and `cli/oracle/jsonl` (JSONL parsing,
shaped RL reward monotonicity, and JSONL result formatting).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/oracle` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_grammar_exports() -> bool`

Verifies all four `(GBNF|EBNF) x (trn|spec)` grammar exporters include core language/spec rules.

### `test_jsonl_parse_and_rewards() -> bool`

Verifies JSONL request unescaping, integer ID coercion, shaped reward monotonicity, and JSONL
result formatting.
