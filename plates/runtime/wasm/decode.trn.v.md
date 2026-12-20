# runtime/wasm/decode

Zero-copy WebAssembly 1.0 binary decoder, LEB128 reader, and O(N) structured control-flow
pre-indexer (`block` / `loop` / `if` / `else` / `end` jump table builder).

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `has_wasm_magic(src: bytes) -> bool`

Returns `true` iff `src` begins with the standard 8-byte core WebAssembly 1.0 header
`\0asm\x01\x00\x00\x00`.

| src | returns |
| --- | --- |
| b"\x00asm\x01\x00\x00\x00" | true |
| b"\x00asm\x0d\x00\x01\x00" | false |
| b"\x00asm" | false |
| "" | false |

### `read_uleb32(src: bytes, pos: int, end: int, out: buf) -> bool`

Decodes an unsigned 32-bit LEB128 integer from `src[pos..end]`, storing `[value, next_pos]` into
`out[0..2]` and returning `false` if truncated or invalid.

- Given `len(out) >= 2 and 0 <= pos <= end <= len(src)`

### `read_sleb32(src: bytes, pos: int, end: int, out: buf) -> bool`

Decodes a signed 32-bit LEB128 integer from `src[pos..end]`, storing `[signed_value, next_pos]`
into `out[0..2]` and returning `false` if truncated or invalid.

- Given `len(out) >= 2 and 0 <= pos <= end <= len(src)`

### `read_sleb64(src: bytes, pos: int, end: int, out: buf) -> bool`

Decodes a signed 64-bit LEB128 integer from `src[pos..end]`, storing `[signed_value, next_pos]`
into `out[0..2]` and returning `false` if truncated or invalid.

- Given `len(out) >= 2 and 0 <= pos <= end <= len(src)`

### `decode_module(wasm: bytes) -> WasmMod`

Decodes all standard Wasm 1.0 sections (Type, Import, Function, Table, Memory, Global, Export,
Start, Element, Code, Data) and pre-indexes structured control-flow jump targets for every defined
function body. On error, sets `result.err_code != 0`.

### `decode_module_headers(wasm: bytes) -> WasmMod`

Decodes all standard Wasm 1.0 sections (up to `65536` items per section) without building the
interpreter's control-flow jump table (`cf_tbl`), for zero-limit streaming AOT compilation.
On error, sets `result.err_code != 0`.

### `find_export_func(wasm: bytes, m: WasmMod, name: bytes) -> int`

Looks up an exported function named `name` in `m`, returning its Wasm function index (`>= 0`) or
`-1` if not found.

- Returns `result >= -1`

### `skip_imm(src: bytes, op: int, pos: int, end: int, tmp: buf) -> int`

Advances `pos` past any immediate operands of Wasm opcode `op` (including `block`/`loop`/`if`
blocktype `sleb32` immediates for `0x02..0x04`) within `src[pos..end]`, returning the next byte
offset or `-1` on truncated/invalid immediates.

- Given `len(tmp) >= 3 and 0 <= pos <= end <= len(src)`
- Returns `-1 <= result <= end`
