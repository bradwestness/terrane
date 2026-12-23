# cli/plate/consts

Tree-shaken cross-plate `## Constants` (`ns::CONST` / `alias::CONST`) emitter for `cli/plate/linker`.
Scans a linked module body for mangled `Dep_<ns>__<NAME>` constant references and emits `(const ...)`
declarations only for referenced public constants declared in `## Constants` of direct dependency
plates or loaded dependencies' declared plates.

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Overflow: checked

## Behavior

### `collect_referenced_dep_consts(body_text: bytes, direct_plate_ids: buf, direct_plate_cnt: int, plate_meta: buf, plate_cnt: int, cat_mems: buf, cat_mem_cnt: int, mem_deps: buf, mem_dep_cnt: int, cat_text: bytes) -> bytes`

Returns newline-prefixed `(const Dep_<ns>__<NAME> <type> <val>)` S-expression items for every public
dependency constant referenced by `body_text` from an allowed dependency plate.

- Given `0 <= direct_plate_cnt <= 128 and direct_plate_cnt <= len(direct_plate_ids)`
- Given `0 <= plate_cnt <= 128 and plate_cnt * 8 <= len(plate_meta)`
- Given `0 <= cat_mem_cnt <= 1024 and cat_mem_cnt * 14 <= len(cat_mems)`
- Given `0 <= mem_dep_cnt <= 4096 and mem_dep_cnt * 6 <= len(mem_deps)`
- Returns `len(result) >= 0`
