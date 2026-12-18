# cli/workspace/policy

Self-hosted monotonic policy-chain composer, violation message formatter, ancestor `_plate.trn.v.md`
loader (composing capabilities, budgets, SMT overflow mode, complexity ceilings, and `## Bindings`),
and `**/tests/*.trn.v.md` test-spec discoverer.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `compose_policy_chain(req_tlv: bytes) -> bytes`

Composes `policy_cnt` policy headers `[u32 label, 9 x i64 (caps, wasm, arena, fuel, c0..c4)]`
outermost-to-innermost via `compiler/plate_linker::apply_policy_ceiling`, then optionally onto a
child header (`[u8 has_child, 9 x i64]`). Returns `[0, 9 x i64 effective, u32 viol_cnt, (u32 msg)*]`
or `[1, utf8_error]`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

#### Case "empty request returns error"
- req_tlv: b""
- returns: b"\x01compose_policy_chain: truncated request"

### `compose_ancestor_plates(req_tlv: bytes) -> bytes`

Parses `file_cnt` raw ancestor `_plate.trn.v.md` files `[u32 label, u32 raw_md]` outermost-to-innermost
via `compiler/spec_parser::parse_spec_md`, extracts complexity ceilings via
`compiler/plate_linker::read_sbuf_complexity` and `## Bindings` (`REC_BINDING = 36`), composes
all ceilings (optionally onto a child header `[u8 has_child, 9 x i64]`), and returns
`[0, u8 had_any, 9 x i64 effective, u32 viol_cnt, (u32 msg)*, u32 bind_cnt, (u32 iface, u32 target)*]`
or `[1, utf8_error]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

#### Case "empty request returns error"
- req_tlv: b""
- returns: b"\x01compose_ancestor_plates: truncated request"

### `discover_test_specs() -> bytes`

Walks the confined filesystem root via `std/fs/file::list_files`, returning sorted relative paths
for all `**/tests/*.trn.v.md` test specs (excluding `_plate.trn.v.md` and `.git`, `.trn`, `target`,
`site-dist`, `node_modules` directories) as `[0, u32 cnt, (u32 rel_path)*]`.

- Returns `len(result) >= 5`
