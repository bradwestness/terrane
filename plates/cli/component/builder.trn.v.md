# cli/component/builder

Low-level WebAssembly Component Model binary section builder (`\0asm\x0d\x00\x01\x00`)
tracking component type, function, core-module, core-instance, and alias index spaces,
nominal type export deduplication, and full Component assembly from resolved Canonical ABI tables.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/component` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `assemble_component(core_wasm: bytes, str_pool_in: bytes, flat_pool: bytes, ty_tbl: buf, ty_cnt: int, items_tbl: buf, vpay_tbl: buf, exp_tbl: buf, exp_cnt: int, exp_params: buf, scalar_caps: buf, scalar_cnt: int, mem_caps: buf, mem_cnt: int, res_tbl_in: buf, res_cnt_in: int, has_mem: bool, has_heap: bool) -> bytes`

Assembles a complete WebAssembly Component Model binary (`\0asm\x0d\x00\x01\x00`) wrapping
`core_wasm` with Canonical ABI export adapters, host capability imports, memory import
trampolines/fixups, nominal type exports, and `canon lift`/`canon lower` wiring.

- Given `len(core_wasm) >= 8 and len(core_wasm) <= 33554432 and 0 <= ty_cnt <= 256 and len(ty_tbl) >= 3584 and len(items_tbl) >= 4096 and len(vpay_tbl) >= 2048 and 0 <= exp_cnt <= 256 and len(exp_tbl) >= 1792 and len(exp_params) >= 3072 and 0 <= scalar_cnt <= 32 and len(scalar_caps) >= 32 and 0 <= mem_cnt <= 32 and len(mem_caps) >= 32 and 0 <= res_cnt_in <= 512 and len(res_tbl_in) >= 1024`
- Returns `len(result) >= 8`
