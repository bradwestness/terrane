# cli/component/lift

Core WebAssembly Canonical ABI adapter module generators (`build_import_shim_module`,
`build_import_fixup_module`, and `build_export_adapter_module`) bridging Terrane Core Wasm
packed `i64` arena handles and multi-value value structs to Component Model Canonical ABI
lifting and lowering.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/component` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `build_import_shim_module(mem_caps: buf, mem_cnt: int) -> bytes`

Builds the trampoline Core Module exporting `__shim_table` and forwarding functions for memory-using host capability imports (`mem_caps[0..mem_cnt]`).

- Given `0 <= mem_cnt <= 64 and len(mem_caps) >= mem_cnt`
- Returns `len(result) >= 8`

### `build_import_fixup_module(mem_caps: buf, mem_cnt: int) -> bytes`

Builds the fixup Core Module populating `__shim_table` with wrappers bridging Terrane packed `i64` handles to `canon lower`-ed `(ptr, len)` / `retptr` host imports.

- Given `0 <= mem_cnt <= 64 and len(mem_caps) >= mem_cnt`
- Returns `len(result) >= 8`

### `build_export_adapter_module(str_pool: bytes, flat_pool: bytes, ty_tbl: buf, ty_cnt: int, items_tbl: buf, vpay_tbl: buf, exp_tbl: buf, exp_cnt: int, exp_params: buf, has_mem: bool, has_heap: bool) -> bytes`

Builds the Canonical ABI export adapter Core Module exporting `memory`, `cabi_realloc`, and `cabi_<name>` wrappers for every exported function in `exp_tbl[0..exp_cnt]`.

- Given `0 <= ty_cnt <= 256 and len(ty_tbl) >= 3584 and len(items_tbl) >= 4096 and len(vpay_tbl) >= 2048 and 0 <= exp_cnt <= 256 and len(exp_tbl) >= 1792 and len(exp_params) >= 3072`
- Returns `len(result) >= 8`
