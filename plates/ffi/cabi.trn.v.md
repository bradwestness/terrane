# ffi/cabi

Capability-gated dynamic C ABI helpers (`Only: alloc, ffi`) wrapping the 12 native `ffi.*` host
intrinsics (`ffi.open`, `ffi.sym`, `ffi.close`, `ffi.call`, `ffi.call_f64`, `ffi.bytes_ptr`,
`ffi.buf_ptr`, `ffi.read_bytes`, `ffi.read_cstr`, `ffi.write_bytes`, `ffi.read_i64`, `ffi.write_i64`)
with ergonomic typed call wrappers (`ffi_call0`..`ffi_call6`, `ffi_call_f64_1`/`2`) and Z3-verified
C-string / handle helpers.

## Permissions
- Only: `alloc, ffi`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max fn params: <= 10
- Overflow: checked

## Behavior

### `ffi_cstr(s: bytes) -> bytes`

Copies `s` into a fresh arena byte slice with a trailing NUL (`0x00`) terminator suitable for passing
to C APIs via `ffi_bytes_ptr` or `ffi_open`/`ffi_sym`.

- Given `len(s) <= 65535`
- Returns `len(result) == len(s) + 1 and load_u8(result, len(s)) == 0`

| s | returns |
| --- | --- |
| "" | b"\x00" |
| "sqlite3" | b"sqlite3\x00" |

#### Fuzz (10 runs, `s`: bytes(0..=32))
- `len(ffi_cstr(s)) == len(s) + 1`

### `ffi_is_valid_handle(h: int) -> bool`

Returns `true` iff a dynamic library handle or symbol address `h` is non-null (`h != 0`).

- Returns `result == (h != 0)`

| h | returns |
| --- | --- |
| 0 | false |
| 4096 | true |
| -1 | true |

### `ffi_is_null_ptr(p: int) -> bool`

Returns `true` iff raw C pointer `p` is null (`p == 0`).

- Returns `result == (p == 0)`

| p | returns |
| --- | --- |
| 0 | true |
| 1 | false |

### `ffi_alloc_out_ptr() -> buf`

Allocates a zero-initialized 1-word `buf` suitable for C out-parameters (such as `sqlite3 **ppDb`)
whose address is obtained via `ffi_buf_ptr`.

- Returns `len(result) == 1`

### `ffi_open(lib_name: bytes) -> int`

Loads a dynamic shared library by name or path (automatically NUL-terminated), returning a non-zero
OS library handle on success or `0` on failure.

- Given `len(lib_name) <= 4096`
- Unchecked: `dynamic C FFI OS loader boundary (dlopen / LoadLibraryA)`

### `ffi_open_any(c1: bytes, c2: bytes, c3: bytes) -> int`

Attempts to load up to three candidate shared-library names/paths in order, returning the first
non-zero handle or `0` if none succeed.

- Given `len(c1) <= 4096 and len(c2) <= 4096 and len(c3) <= 4096`
- Unchecked: `dynamic C FFI OS loader boundary (dlopen / LoadLibraryA)`

### `ffi_sym(handle: int, sym_name: bytes) -> int`

Resolves an exported C symbol `sym_name` (automatically NUL-terminated) from library `handle`,
returning its function or data pointer (`!= 0`) or `0` if not found.

- Given `len(sym_name) <= 4096`
- Unchecked: `dynamic C FFI OS symbol lookup boundary (dlsym / GetProcAddress)`

### `ffi_close(handle: int) -> int`

Unloads a previously opened dynamic shared library handle, returning `0` on success.

- Unchecked: `dynamic C FFI OS library close boundary (dlclose / FreeLibrary)`

### `ffi_call0(fn_ptr: int) -> int`

Invokes a 0-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call1(fn_ptr: int, a0: int) -> int`

Invokes a 1-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call2(fn_ptr: int, a0: int, a1: int) -> int`

Invokes a 2-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call3(fn_ptr: int, a0: int, a1: int, a2: int) -> int`

Invokes a 3-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call4(fn_ptr: int, a0: int, a1: int, a2: int, a3: int) -> int`

Invokes a 4-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call5(fn_ptr: int, a0: int, a1: int, a2: int, a3: int, a4: int) -> int`

Invokes a 5-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call6(fn_ptr: int, a0: int, a1: int, a2: int, a3: int, a4: int, a5: int) -> int`

Invokes a 6-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call_many(fn_ptr: int, args: buf, argc: int) -> int`

Invokes a C function with `argc` (`0..=16`) integer/pointer arguments packed in `args[0..argc]`.

- Given `argc >= 0 and argc <= 16 and argc <= len(args)`
- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call7(fn_ptr: int, a0: int, a1: int, a2: int, a3: int, a4: int, a5: int, a6: int) -> int`

Invokes a 7-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call8(fn_ptr: int, a0: int, a1: int, a2: int, a3: int, a4: int, a5: int, a6: int, a7: int) -> int`

Invokes an 8-argument C function returning an integer or pointer.

- Unchecked: `dynamic C FFI native call boundary`

### `ffi_call_f64_1(fn_ptr: int, f0: f64) -> f64`

Invokes a 1-argument IEEE-754 `double` C function (such as `libm` `sqrt`) returning `f64`.

- Unchecked: `dynamic C FFI native f64 call boundary`

### `ffi_call_f64_2(fn_ptr: int, f0: f64, f1: f64) -> f64`

Invokes a 2-argument IEEE-754 `double` C function (such as `libm` `pow`) returning `f64`.

- Unchecked: `dynamic C FFI native f64 call boundary`

### `ffi_call_f64_raw(fn_ptr: int, iargs: buf, fargs: buf) -> f64`

Invokes a C function with integer/pointer registers loaded from `iargs` and floating-point registers
loaded from `fargs` (IEEE-754 bit patterns), returning `f64`.

- Given `len(iargs) >= 8 and len(fargs) >= 8`
- Unchecked: `dynamic C FFI native f64 call boundary`

### `ffi_bytes_ptr(b: bytes) -> int`

Returns the raw native data pointer backing `b` (or `0` for empty slices).

- Unchecked: `dynamic C FFI raw pointer boundary`

### `ffi_buf_ptr(b: buf) -> int`

Returns the raw native `int64_t*` data pointer backing `b` (or `0` for empty buffers).

- Unchecked: `dynamic C FFI raw pointer boundary`

### `ffi_read_bytes(ptr: int, n: int) -> bytes`

Copies `n` bytes (`0 <= n <= 16777216`) from raw C pointer `ptr` into a new Terrane `bytes` slice.

- Given `n >= 0 and n <= 16777216`
- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_read_cstr(ptr: int, max_len: int) -> bytes`

Reads a NUL-terminated C string from `ptr` up to `max_len` bytes (`0 <= max_len <= 16777216`) into
a Terrane `bytes` slice (excluding the trailing NUL).

- Given `max_len >= 0 and max_len <= 16777216`
- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_write_bytes(ptr: int, data: bytes) -> int`

Copies all bytes of `data` to raw C pointer `ptr`, returning bytes written (`0` if `ptr == 0`).

- Unchecked: `dynamic C FFI raw memory write boundary`

### `ffi_read_i64(ptr: int, byte_off: int) -> int`

Reads a little-endian 64-bit integer from `ptr + byte_off` (`0` if `ptr == 0`).

- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_write_i64(ptr: int, byte_off: int, val: int) -> int`

Writes a little-endian 64-bit integer `val` to `ptr + byte_off`, returning `1` on success or `0`
if `ptr == 0`.

- Unchecked: `dynamic C FFI raw memory write boundary`

### `ffi_read_u32(ptr: int, byte_off: int) -> int`

Reads an unsigned little-endian 32-bit integer from `ptr + byte_off` (`0` if `ptr == 0`).

- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_read_i32(ptr: int, byte_off: int) -> int`

Reads a sign-extended little-endian 32-bit integer from `ptr + byte_off` (`0` if `ptr == 0`).

- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_write_u32(ptr: int, byte_off: int, val: int) -> int`

Writes a little-endian 32-bit integer `val` to `ptr + byte_off`, returning `4` on success or `0`
if `ptr == 0`.

- Unchecked: `dynamic C FFI raw memory write boundary`

### `ffi_read_u16(ptr: int, byte_off: int) -> int`

Reads an unsigned little-endian 16-bit integer from `ptr + byte_off` (`0` if `ptr == 0`).

- Unchecked: `dynamic C FFI raw memory read boundary`

### `ffi_write_u16(ptr: int, byte_off: int, val: int) -> int`

Writes a little-endian 16-bit integer `val` to `ptr + byte_off`, returning `2` on success or `0`
if `ptr == 0`.

- Unchecked: `dynamic C FFI raw memory write boundary`

### `ffi_i32_sext(v: int) -> int`

Sign-extends the low 32 bits of `v` into a signed 64-bit integer.

- Returns `result >= -2147483648 and result <= 2147483647`

| v | returns |
| --- | --- |
| 0 | 0 |
| 100 | 100 |
| 4294967295 | -1 |
| 4294967294 | -2 |

### `ffi_trampoline(slot: int, ret_val: int) -> int`

Configures fixed-slot C-ABI callback trampoline `slot` (`0 <= slot < 16`) with static return value
`ret_val` and returns a non-zero executable C function pointer (in `.text`, zero RWX). When C code
invokes the trampoline with `(a0, a1, a2, a3)`, it appends `[slot, a0, a1, a2, a3]` into the
bounded 64-entry native event ring (dropping newest entries when full) and immediately returns
`ret_val` without re-entering Terrane code. On Windows x86-64, passing `DefWindowProcA`/`W` as
`ret_val` on slot `15` enables a native `WndProc` fast path that intercepts `WM_CLOSE`,
`WM_DESTROY`, `WM_COMMAND`, `WM_APP+1`, `WM_SETTINGCHANGE`, and `WM_SIZE` and tail-calls
`DefWindowProc` for all other messages.

- Given `slot >= 0 and slot < 16`
- Unchecked: `dynamic C FFI event-ring trampoline boundary`

### `ffi_poll_event(out: buf) -> bool`

Dequeues the oldest pending native callback event from the bounded 64-entry event ring into
`out[0..5]` (`[slot, a0, a1, a2, a3]`). Returns `true` if an event was dequeued, or `false` if the
ring is empty.

- Given `len(out) >= 5`
- Unchecked: `dynamic C FFI event-ring dequeue boundary`
