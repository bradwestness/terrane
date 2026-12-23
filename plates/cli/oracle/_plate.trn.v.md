# cli/oracle

Grammar-constrained decoding (`GBNF` / `EBNF` grammar exporters for `.trn` and `.trn.v.md`) and
JSONL RL/GRPO verification oracle codec + dense shaped reward calculator (`cli/oracle`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked
