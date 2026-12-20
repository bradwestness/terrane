# cli/plate/parts

Multi-file private `.trn/<module>/*.trn` loader and merger. Allows a single human-reviewed
`<module>.trn.v.md` specification to be implemented across multiple lexicographically sorted private
`.trn` files inside `<dir>/.trn/<module>/` (each sharing `(module <ns> ...)` and supporting
file-scoped `(use <target> as <alias>)` aliases), merging all `const`, `struct`, `enum`, and `fn`
items into one canonical `(module <ns> ...)` source before checking, proving, and linking.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Overflow: checked

## Behavior

### `merge_module_parts(req_tlv: bytes) -> bytes`

Merges 1..=64 `(path, src)` Terrane module fragments encoded in `req_tlv`
(`[u32_le count]([u32_le path_len][path][u32_le src_len][src])*`) into `[0][merged_module_src]` or
`[1][error_msg]`. Expands per-part `(use ...)` aliases (with later fragments that omit `(use ...)`
inheriting the first fragment's `(use ...)` aliases) and verifies every fragment declares the same
`(module <ns> ...)` namespace.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| "" | b"\x01truncated module parts request" |

### `has_module_at_path(mod_path: bytes) -> bool`

Returns `true` if `mod_path` exists as a `.trn` file or as a directory containing at least one direct `*.trn` fragment.

- Given `len(mod_path) <= 2048`

### `read_module_at_path(mod_path: bytes) -> bytes`

Loads a single `.trn` file or merges all sorted direct `*.trn` fragments under directory `mod_path`,
returning `[0][module_src]` on success or `[1][error_msg]` when missing, ambiguous (both `<stem>.trn`
and `<stem>/*.trn` exist), or malformed.

- Given `len(mod_path) <= 2048`
- Returns `len(result) >= 1`

### `parse_link_bindings(req_tlv: bytes, deps_start: int, dep_count: int) -> bytes`

Skips `dep_count` dependency entries starting at `deps_start` inside a `link_module` request TLV and
decodes any optional trailing `[u32 count]([u32 iface_len][iface][u32 impl_len][impl])*` bindings
section into flat NUL-delimited `iface\0impl\0...` pairs.

- Given `len(req_tlv) <= 4194304 and 0 <= deps_start <= len(req_tlv) and 0 <= dep_count <= 256`
- Returns `len(result) <= 65536`

### `harvest_plate_bindings(root_count: int, plate_name: bytes, cur_binds: bytes) -> bytes`

Reads `<root>/<plate_name>/_plate.trn.v.md` (when present) and appends any `## Bindings`
(`iface = impl`) entries not already bound in `cur_binds`.

- Given `0 <= root_count <= 64 and len(plate_name) <= 256 and len(cur_binds) <= 65536`
- Returns `len(result) <= 65536`

### `lookup_binding(binds: bytes, iface: bytes) -> bytes`

Looks up `iface` in flat NUL-delimited `iface\0impl\0...` bindings, returning `impl` or `""`.

- Given `len(binds) <= 65536 and len(iface) <= 256`

### `plan_has_members(plan: bytes) -> bool`

Returns `true` iff a `resolve_plate_at` TLV (`plan`) has `status == 0` and at least one concrete member.

- Given `len(plan) <= 4194304`

### `alias_plate_plan(plan: bytes, alias_ns: bytes) -> bytes`

Rewrites a single-member `resolve_plate_at` TLV so its plate name and member namespace are aliased to
`alias_ns` while keeping the underlying concrete `spec_rel` and `mod_rel` paths intact.

- Given `len(plan) <= 4194304 and len(alias_ns) <= 256`
- Returns `len(result) >= 1`
