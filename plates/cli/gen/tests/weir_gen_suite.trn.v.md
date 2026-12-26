# cli/gen/tests/weir_gen_suite

Native unit tests for `cli/gen/weir` (`terrane gen weir`), verifying Mermaid `flowchart`
parsing, Weir shape/annotation extraction, structural and capability-ceiling validation,
deterministic Weir Plate bundle emission, and BLAKE3 `gen.lock` compatibility.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/gen` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_weir_mermaid_parse_and_emit() -> bool`
Verifies valid damped feedback Mermaid topology parsing, File Bundle TLV structure (6 files
including `gen.lock`), and `## Permissions` propagation.

### `test_weir_rejects_undamped_missing_dlq_and_cap_escalation() -> bool`
Verifies fail-closed rejection of undamped feedback loops, valves missing `==>` DLQ fallbacks,
and node capability tags exceeding `## Permissions`.
