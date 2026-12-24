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

### `eff_name_for_bit(bit: int) -> bytes`

Returns the canonical lowercase Terrane capability name for a single effect bit (`1..=2048`), or `"unknown"`.

- Returns `len(result) >= 2`

| bit | returns |
| --- | --- |
| 1 | "alloc" |
| 2 | "io" |
| 64 | "http" |
| 1024 | "wasm" |
| 2048 | "proc" |
| 4096 | "dom" |
| 8192 | "ffi" |
| 0 | "unknown" |

### `format_policy_violations(pol_hdr: buf, pol_label: bytes, child_hdr: buf, res: buf) -> bytes`

Formats all capability, resource-budget, SMT overflow mode, and complexity ceiling violations
from `compiler/plate_linker::apply_policy_ceiling` result `res` as `[u32 count, (u32 msg)*]`.

- Given `len(pol_hdr) >= 22 and len(child_hdr) >= 22 and len(res) >= 13 and len(pol_label) <= 4096`
- Returns `len(result) >= 4`

### `check_module_capabilities(req_tlv: bytes) -> bytes`

Validates capability allow/deny conflicts and per-function effect masks against packed `cap_flags`
via `compiler/plate_linker::check_module_caps`. Input:
`[i64 cap_flags, u8 mode (0=verify, 1=plate_enforce), u32 fn_cnt, (u32 fn_name, u16 fn_mask)*]`.
Returns `[0, u32 fail_cnt, (u32 msg)*]` or `[1, utf8_error...]`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

#### Case "empty request returns error"
- req_tlv: b""
- returns: b"\x01check_module_capabilities: truncated request"

### `discover_test_specs() -> bytes`

Walks the confined filesystem root via `std/fs/file::list_files`, returning sorted relative paths
for all `**/tests/*.trn.v.md` test specs (excluding `_plate.trn.v.md` and `.git`, `.trn`, `target`,
`site-dist`, `node_modules` directories) as `[0, u32 cnt, (u32 rel_path)*]`.

- Returns `len(result) >= 5`
