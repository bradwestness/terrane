# native/common/grow_code

Growable machine-code, function-offset table, and relocation buffer (`GrowCode`) for streaming
native AOT code emission up to `64 MiB` (`67108864` bytes), `65536` functions, and `1048576`
call relocations with zero upfront max-size allocation.

## Constants
- `GC_MAX_CODE = 65011712`
- `GC_MAX_FNS = 65536`
- `GC_MAX_RELOCS = 1048576`

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Overflow: checked

## Behavior

### `gc_new(init_cap: int, n_fns: int) -> GrowCode`

Allocates a growable machine-code buffer with initial capacity `init_cap` (clamped to `[4096, 67108864]`)
and function offset table sized for `n_fns` entries (clamped to `[1, 65536]`, initialized to `-1`).

### `gc_append_bytes(gc: GrowCode, src: bytes, off: int, n: int) -> unit`

Appends `src[off..off+n]` to `gc.code`, doubling capacity as needed up to `GC_MAX_CODE`.

- Given `0 <= off <= len(src) and 0 <= n <= len(src) - off`

### `gc_u8(gc: GrowCode, b: int) -> unit`

Appends one byte `b & 0xff` to `gc.code`.

### `gc_u32_le(gc: GrowCode, v: int) -> unit`

Appends a 32-bit little-endian integer `v` to `gc.code`.

### `gc_i64_le(gc: GrowCode, v: int) -> unit`

Appends a 64-bit little-endian integer `v` to `gc.code`.

### `gc_patch_u32_le(gc: GrowCode, off: int, v: int) -> unit`

Overwrites the 32-bit little-endian word at byte offset `off` inside `gc.code`.

### `gc_patch_x64_rel32(gc: GrowCode, disp_off: int, target_off: int) -> unit`

Patches an x86-64 `rel32` displacement at `disp_off` targeting `target_off`.

### `gc_patch_a64_branch(gc: GrowCode, insn_off: int, target_off: int, is_call: bool) -> unit`

Patches an AArch64 `B` (`is_call == false`) or `BL` (`is_call == true`) at `insn_off` targeting `target_off`.

### `gc_set_fn_off(gc: GrowCode, idx: int, off: int) -> unit`

Records machine-code offset `off` for function index `idx`.

### `gc_get_fn_off(gc: GrowCode, idx: int) -> int`

Returns the recorded machine-code offset for function index `idx`, or `-1`.

### `gc_add_reloc(gc: GrowCode, patch_off: int, target_fidx: int) -> unit`

Appends a call relocation `(patch_off, target_fidx)`, growing the relocation buffer on demand.

### `gc_finish_bytes(gc: GrowCode) -> bytes`

Returns a slice of the emitted `gc.clen` bytes (or empty bytes on error).

- Returns `len(result) <= 65011712`
