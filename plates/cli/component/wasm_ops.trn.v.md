# cli/component/wasm_ops

Low-level WebAssembly 1.0/2.0 core instruction, section, function-body, and `cabi_realloc`
binary emitters shared by `cli/component/lift` and `cli/component/emit`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/component` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `push_local_get(c: std/alloc/str_buf::StrBuf, idx: int) -> unit`

Appends `local.get <idx>` (`0x20`) to `c`.

- Given `0 <= idx <= 1000000`

### `push_local_set(c: std/alloc/str_buf::StrBuf, idx: int) -> unit`

Appends `local.set <idx>` (`0x21`) to `c`.

- Given `0 <= idx <= 1000000`

### `push_local_tee(c: std/alloc/str_buf::StrBuf, idx: int) -> unit`

Appends `local.tee <idx>` (`0x22`) to `c`.

- Given `0 <= idx <= 1000000`

### `push_i32_const(c: std/alloc/str_buf::StrBuf, v: int) -> unit`

Appends `i32.const <v>` (`0x41`) to `c`.

- Given `-2147483648 <= v <= 2147483647`

### `push_i64_const(c: std/alloc/str_buf::StrBuf, v: int) -> unit`

Appends `i64.const <v>` (`0x42`) to `c`.

- Given `-2147483648 <= v <= 2147483647`

### `push_call(c: std/alloc/str_buf::StrBuf, idx: int) -> unit`

Appends `call <idx>` (`0x10`) to `c`.

- Given `0 <= idx <= 1000000`

### `push_i32_load(c: std/alloc/str_buf::StrBuf, align: int, off: int) -> unit`

Appends `i32.load align=<align> offset=<off>` (`0x28`) to `c`.

- Given `0 <= align <= 4 and 0 <= off <= 100000000`

### `push_i64_load(c: std/alloc/str_buf::StrBuf, align: int, off: int) -> unit`

Appends `i64.load align=<align> offset=<off>` (`0x29`) to `c`.

- Given `0 <= align <= 4 and 0 <= off <= 100000000`

### `push_i32_store(c: std/alloc/str_buf::StrBuf, align: int, off: int) -> unit`

Appends `i32.store align=<align> offset=<off>` (`0x36`) to `c`.

- Given `0 <= align <= 4 and 0 <= off <= 100000000`

### `push_i32_store8(c: std/alloc/str_buf::StrBuf, off: int) -> unit`

Appends `i32.store8 align=0 offset=<off>` (`0x3A`) to `c`.

- Given `0 <= off <= 100000000`

### `push_i64_store(c: std/alloc/str_buf::StrBuf, align: int, off: int) -> unit`

Appends `i64.store align=<align> offset=<off>` (`0x37`) to `c`.

- Given `0 <= align <= 4 and 0 <= off <= 100000000`

### `push_pack_handle(c: std/alloc/str_buf::StrBuf, ptr_l: int, len_l: int) -> unit`

Emits `(i64.extend_i32_u(ptr_l) << 32) | i64.extend_i32_u(len_l)` onto the Wasm stack.

- Given `0 <= ptr_l <= 1000000 and 0 <= len_l <= 1000000`

### `push_pack_handle_const_len(c: std/alloc/str_buf::StrBuf, ptr_l: int, length: int) -> unit`

Emits `(i64.extend_i32_u(ptr_l) << 32) | i64.const(length)` onto the Wasm stack.

- Given `0 <= ptr_l <= 1000000 and 0 <= length <= 1000000`

### `push_unpack_ptr(c: std/alloc/str_buf::StrBuf, handle_l: int, dst_ptr_l: int) -> unit`

Emits `local.set dst_ptr_l (i32.wrap_i64 (i64.shr_u handle_l 32))`.

- Given `0 <= handle_l <= 1000000 and 0 <= dst_ptr_l <= 1000000`

### `push_load_disc(c: std/alloc/str_buf::StrBuf, base_l: int, off: int, case_count: int) -> unit`

Loads a Canonical ABI enum/variant discriminant (`u8`, `u16`, or `u32`) at `base_l + off`.

- Given `0 <= base_l <= 1000000 and 0 <= off <= 100000000 and 0 <= case_count <= 1000000`

### `push_store_disc(c: std/alloc/str_buf::StrBuf, off: int, case_count: int) -> unit`

Stores a Canonical ABI enum/variant discriminant (`u8`, `u16`, or `u32`) at offset `off`.

- Given `0 <= off <= 100000000 and 0 <= case_count <= 1000000`

### `encode_func_body(locals: bytes, code: bytes) -> bytes`

Run-length encodes `locals` (`0x7F`/`0x7E` per extra local), appends `code` + `0x0B` (`end`), and frames the body with a ULEB128 byte-length prefix.

- Given `len(locals) <= 4096 and len(code) <= 1048576`
- Returns `len(result) >= 3`

### `build_cabi_realloc_body() -> bytes`

Emits the framed WebAssembly function body for overflow-checked aligned `cabi_realloc`.

- Returns `len(result) >= 64`

### `push_type_section(out: std/alloc/str_buf::StrBuf, sigs: buf, sig_cnt: int, sig_pool: bytes) -> unit`

Encodes a Core Wasm Type Section (ID 1) from `sigs[0..sig_cnt]` (`4` words/sig: `[p_off, p_len, r_off, r_len]` indexing `0x7F`/`0x7E` valtype bytes in `sig_pool`).

- Given `0 <= sig_cnt <= 512 and len(sigs) >= sig_cnt * 4`
