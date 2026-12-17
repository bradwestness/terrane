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
`[1][error_msg]`. Expands per-part `(use ...)` aliases independently and verifies every fragment
declares the same `(module <ns> ...)` namespace.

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
