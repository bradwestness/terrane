# cli/plate/linker

Capability-attenuated cross-plate dependency linker and call-graph tree-shaker. Resolves direct and
transitive `## Dependencies` plates across one or more capability-confined filesystem search roots,
verifies BLAKE3 Merkle hash pins on every edge, expands `(use <module> as <alias>)` module aliases,
imports referenced public `## Constants` (`ns::CONST` / `alias::CONST`), enforces visibility and
monotonic per-call-edge capability attenuation (`allow: ...`), overlays imported `.trn.v.md`
contracts and `## Invariants`, rewrites dependency IR namespaces, caches rewritten module objects in
`.terrane/cache/trno/<blake3>.trno` when writable, and merges only transitively reachable functions,
structs, and enums into a linked `.trn` module.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `link_module(req_tlv: bytes) -> bytes`

Links a consumer module described by `req_tlv` (`[u32_le root_count][u32_le mod_len][mod_src][u32_le dep_count]([u32_le plate_len][plate][u32_le hash_len][hash][i64_le allow_mask])*` plus optional trailing `[u32_le bind_count]([u32_le iface_len][iface][u32_le impl_len][impl])*` DI interface bindings) against its declared plate dependencies (and, automatically, sibling modules within its own parent Plate namespace without requiring a self-referential `## Dependencies` entry) inside the capability-confined filesystem. Returns `[0][u32_le linked_len][linked_mod_src][u32_le imp_count][imp_qnames...][u32_le plate_count][plate_summaries...][u32_le dep_inv_count]([u16_le ty_len][ty][u32_le expr_len][expr])*` on success, or `[1][u32_le err_count][err_msgs...]` on dependency, hash-pin, visibility, or capability attenuation failure.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| "" | b"\x01\x01\x00\x00\x00\x16\x00\x00\x00truncated link request" |
| b"\x00\x00\x00\x00\x0a\x00\x00\x00(module a)\x00\x00\x00\x00" | b"\x00\x0a\x00\x00\x00(module a)\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |

### `link_module_with_root(req_tlv: bytes, fallback_root: bytes) -> bytes`

Same as `link_module`, additionally searching `fallback_root` (e.g. an installed toolchain's bundled `plates/` directory containing `std/` and `ext/`) whenever `root_count == 0` and a dependency plate is not present in the local workspace or `.terrane/vendor/plates/`.

- Given `len(req_tlv) <= 4194304 and len(fallback_root) <= 1024`
- Returns `len(result) >= 1`
