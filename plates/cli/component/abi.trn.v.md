# cli/component/abi

Canonical ABI layout helpers, WIT kebab-case identifier conversion, and WebAssembly binary
LEB128 / name / section framing primitives for Terrane's Component Model encoder and composer.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `to_wit_kebab(raw: bytes) -> bytes`

Converts a Terrane identifier (`snake_case`, `PascalCase`, or namespaced `a/b::c`) into a valid WIT kebab-case identifier matching `compiler/orchestrator::emit_wit`.

- Given `len(raw) <= 1024`
- Returns `len(result) >= 1`

| raw | returns |
| --- | --- |
| "shift_manhattan" | "shift-manhattan" |
| "OrderState" | "order-state" |
| "io.write_bytes" | "io-write-bytes" |
| "123abc" | "v-123abc" |
| "___" | "x" |
| "v1" | "v1" |

### `align_to(offset: int, align: int) -> int`

Rounds non-negative `offset` up to the next multiple of `align` (`align <= 0` treated as `1`).

- Given `0 <= offset <= 100000000 and 0 <= align <= 64`
- Returns `result >= offset`

| offset | align | returns |
| --- | --- | --- |
| 0 | 4 | 0 |
| 1 | 4 | 4 |
| 4 | 4 | 4 |
| 5 | 8 | 8 |
| 7 | 0 | 7 |

### `discriminant_size(case_count: int) -> int`

Returns the Canonical ABI discriminant byte width (`1`, `2`, or `4`) for `case_count` enum/variant cases.

- Given `0 <= case_count <= 1000000`
- Returns `result == 1 or result == 2 or result == 4`

| case_count | returns |
| --- | --- |
| 2 | 1 |
| 256 | 1 |
| 257 | 2 |
| 65536 | 2 |
| 65537 | 4 |

### `push_s32_leb(sb: std/alloc/str_buf::StrBuf, value: int) -> unit`

Appends the signed 32-bit LEB128 encoding of `value` to `sb`.

- Given `-2147483648 <= value <= 2147483647`

### `push_name(sb: std/alloc/str_buf::StrBuf, name: bytes) -> unit`

Appends a WebAssembly length-prefixed UTF-8 name (`uleb128(len) || bytes`) to `sb`.

- Given `len(name) <= 65536`

### `push_section(sb: std/alloc/str_buf::StrBuf, sec_id: int, payload: bytes) -> unit`

Appends a WebAssembly section (`sec_id || uleb128(len(payload)) || payload`) to `sb`.

- Given `0 <= sec_id <= 255 and len(payload) <= 33554432`

### `read_uleb128(src: bytes, pos: int, out_pair: buf) -> bool`

Decodes an unsigned 32-bit LEB128 integer starting at `src[pos]`, writing `[value, next_pos]` into `out_pair[0..2]` on success.

- Given `0 <= pos <= len(src) and len(out_pair) >= 2`
