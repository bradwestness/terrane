# runtime/wasm/memory

Z3-verified bounds-checked WebAssembly 1.0 linear memory supporting 64 KiB page growth
(`memory.grow`), little-endian 8/16/32/64-bit loads and stores, and bulk `memory.copy` /
`memory.fill` with strict overflow and ceiling enforcement.

## Constants
- `PAGE_SIZE = 65536`
- `MAX_RUNTIME_PAGES = 512`

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 100,000
- Overflow: checked

## Invariants
- `WasmMem`: `0 <= pages <= limit_pages and limit_pages <= MAX_RUNTIME_PAGES and len(data) == pages * PAGE_SIZE`

## Behavior

### `mem_new(init_pages: int, max_pages: int, limit_pages: int) -> WasmMem`

Allocates a zero-initialized Wasm linear memory with `init_pages` initial 64 KiB pages, declared
`max_pages`, and runtime hard cap `limit_pages` (clamped to `0..=MAX_RUNTIME_PAGES`).

### `mem_grow(m: WasmMem, delta: int) -> int`

Grows linear memory by `delta` 64 KiB pages, zero-filling the new pages and returning the previous
page count, or `-1` if `delta < 0` or `pages + delta` exceeds `max_pages` or `limit_pages`.

- Returns `result >= -1`

### `mem_in_bounds(byte_len: int, addr: int, size: int) -> bool`

Returns `true` if `[addr, addr + size)` lies completely inside `[0, byte_len)` with zero integer
overflow.

- Given `byte_len >= 0`

| byte_len | addr | size | returns |
| --- | --- | --- | --- |
| 65536 | 0 | 4 | true |
| 65536 | 65532 | 4 | true |
| 65536 | 65533 | 4 | false |
| 65536 | -1 | 1 | false |
| 0 | 0 | 0 | true |
| 0 | 0 | 1 | false |

### `mem_load_u8(m: WasmMem, addr: int, ok: buf) -> int`

Loads an unsigned byte at `addr`, writing `1` to `ok[0]` on success or `0` on out-of-bounds.

- Given `len(ok) >= 1`

### `mem_load_u16(m: WasmMem, addr: int, ok: buf) -> int`

Loads a little-endian unsigned 16-bit integer at `addr`.

- Given `len(ok) >= 1`

### `mem_load_u32(m: WasmMem, addr: int, ok: buf) -> int`

Loads a little-endian unsigned 32-bit integer at `addr`.

- Given `len(ok) >= 1`

### `mem_load_i64(m: WasmMem, addr: int, ok: buf) -> int`

Loads a little-endian signed 64-bit integer at `addr`.

- Given `len(ok) >= 1`

### `mem_store_u8(m: WasmMem, addr: int, val: int) -> bool`

Stores the low 8 bits of `val` at `addr`, returning `false` if out of bounds.

### `mem_store_u16(m: WasmMem, addr: int, val: int) -> bool`

Stores the low 16 bits of `val` in little-endian order at `addr`, returning `false` if out of bounds.

### `mem_store_u32(m: WasmMem, addr: int, val: int) -> bool`

Stores the low 32 bits of `val` in little-endian order at `addr`, returning `false` if out of bounds.

### `mem_store_i64(m: WasmMem, addr: int, val: int) -> bool`

Stores all 64 bits of `val` in little-endian order at `addr`, returning `false` if out of bounds.

### `mem_copy(m: WasmMem, dst: int, src: int, count: int) -> bool`

Copies `count` bytes from `src` to `dst` within `m` (handling overlapping ranges safely),
returning `false` if either range is out of bounds.

### `mem_fill(m: WasmMem, dst: int, val: int, count: int) -> bool`

Fills `count` bytes starting at `dst` with `val & 0xff`, returning `false` if out of bounds.

### `mem_write_bytes(m: WasmMem, dst: int, src: bytes, src_off: int, count: int) -> bool`

Copies `src[src_off..src_off+count]` into linear memory at `dst`, returning `false` on bounds error.

### `mem_read_bytes(m: WasmMem, src: int, count: int, ok: buf) -> bytes`

Copies `count` bytes from linear memory at `src` into a fresh `bytes` buffer, setting `ok[0] = 1`
on success or `0` on bounds error.

- Given `len(ok) >= 1`
