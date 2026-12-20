# native/common/state

Shared codegen state (`EmitState`), AST accessors, symbol/type/const/function collectors,
patchable machine-code buffer helpers, relocation recorders, and literal parsers for all
target-isolated native backends.

## Constants
- `MAX_CODE = 6291456`
- `MAX_RO = 262144`
- `MAX_FNS = 4096`
- `MAX_CONSTS = 2048`
- `MAX_LOCALS = 256`
- `MAX_RELOCS = 49152`
- `MAX_LOOP_DEPTH = 8`
- `MAX_LOOP_PATCHES = 128`
- `MAX_RECUR = 64`
- `MAX_STRUCTS = 64`
- `MAX_FIELDS = 512`
- `MAX_ENUMS = 64`
- `MAX_VARS = 512`
- `MAX_IAT_RELOCS = 2048`
- `OFF_FN = 0`
- `OFF_CONST = 28672`
- `OFF_LOC = 36864`
- `OFF_CALL_REL = 37632`
- `OFF_RO_REL = 135936`
- `OFF_BRK = 234240`
- `OFF_CONT = 234496`
- `OFF_STRUCT = 234752`
- `OFF_FIELD = 235008`
- `OFF_ENUM = 237056`
- `OFF_VAR = 237312`
- `OFF_IAT_REL = 239360`
- `OFF_FN_REACH = 243456`
- `OFF_RT_USED = 247552`
- `OFF_RO_HASH = 247680`
- `RO_HASH_CAP = 8192`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Overflow: checked

## Invariants
- `EmitState`: `len(st) == 128 and len(code) == 6291456 and len(ro) == 262144 and len(tables) == 262144`

## Behavior

### `new_emit_state(node_cnt: int) -> EmitState`

Allocates a fresh `EmitState` initialized for `node_cnt` AST nodes.

- Given `node_cnt >= 0`

### `fail_emit(ctx: EmitState, code: int) -> unit`

Records the first compilation error code in `ctx.st` and marks codegen failed.

### `emit_err_bytes(code: int) -> bytes`

Returns a `[1][utf8_error]` error frame for internal compiler error `code`.

- Returns `len(result) >= 1`

| code | returns |
| --- | --- |
| 1 | "\x01native_emit: missing (module ...)" |
| 2 | "\x01native_emit: missing (fn main ...)" |

### `finish_emit_binary(bin: bytes) -> bytes`

Wraps a non-empty packed executable binary (`<= 67108863` bytes) in `[0][bin]`, or returns a `[1][utf8_error]` frame on overflow/empty output.

- Returns `len(result) >= 1`

| bin | returns |
| --- | --- |
| "" | "\x01native_emit: code or rodata buffer overflow" |

### `ast_kind(ast: buf, n: int) -> int`

Returns AST node kind (`0` atom, `1` list, `-1` invalid) for node `n`.

### `ast_a(ast: buf, n: int) -> int`

Returns the primary payload (byte offset for atom, first child for list) of AST node `n`.

### `ast_b(ast: buf, n: int) -> int`

Returns the byte length for atom AST node `n`, or `0` for non-atoms.

### `ast_next(ast: buf, n: int) -> int`

Returns the next sibling index for AST node `n`, or `-1`.

### `src_span_eq(src: bytes, o1: int, l1: int, o2: int, l2: int) -> bool`

Returns `true` iff `src[o1..o1+l1]` equals `src[o2..o2+l2]`.

### `span_eq_lit(src: bytes, off: int, ln: int, lit: bytes) -> bool`

Returns `true` iff `src[off..off+ln]` equals `lit`.

### `node_eq_lit(src: bytes, ast: buf, n: int, lit: bytes) -> bool`

Returns `true` iff AST node `n` is an atom equal to `lit`.

### `emit_u8(ctx: EmitState, b: int) -> unit`

Appends one byte to `ctx.code`, failing with code `3` on overflow.

### `emit_u32_le(ctx: EmitState, v: int) -> unit`

Appends a 32-bit little-endian integer to `ctx.code`.

### `emit_raw_bytes(ctx: EmitState, blob: bytes) -> unit`

Copies raw machine-code bytes into `ctx.code`.

### `emit_i64_le(ctx: EmitState, v: int) -> unit`

Appends a 64-bit little-endian integer to `ctx.code`.

### `patch_u32_le(ctx: EmitState, off: int, v: int) -> unit`

Patches a 32-bit little-endian integer at byte offset `off` inside `ctx.code`.

### `add_call_reloc(ctx: EmitState, code_off: int, fn_idx: int) -> unit`

Records a function-call relocation at `code_off` targeting function index `fn_idx`.

### `add_ro_reloc(ctx: EmitState, code_off: int, ro_off: int) -> unit`

Records a read-only data relocation at `code_off` targeting rodata offset `ro_off`.

### `add_iat_reloc(ctx: EmitState, code_off: int, iat_idx: int) -> unit`

Records a PE64 IAT slot relocation at `code_off` targeting import table slot `iat_idx`.

### `add_brk_patch(ctx: EmitState, code_off: int) -> unit`

Records a loop `break` branch patch at `code_off` for the current loop depth.

### `add_cont_patch(ctx: EmitState, code_off: int) -> unit`

Records a loop `continue` branch patch at `code_off` for the current loop depth.

### `try_parse_int(src: bytes, off: int, ln: int, res: buf) -> bool`

Parses a decimal, `0x` hex, or boolean literal at `src[off..off+ln]` into `res[1]`.

- Given `len(res) >= 2`

### `intern_str_lit(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Decodes and hash-deduplicates a quoted string literal inside `ctx.ro`, returning `(start_off << 32) | byte_len` or `-1`.

### `resolve_bytes_const(ctx: EmitState, src: bytes, ci: int) -> int`

Lazily interns and caches `bytes` constant `ci` into `ctx.ro`, returning `(start_off << 32) | byte_len` or `-1` so unused `bytes` constants occupy zero `.rodata` bytes.

### `find_local(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up the most recent local variable slot matching `src[off..off+ln]`, or `-1`.

### `add_local_typed(ctx: EmitState, off: int, ln: int, sidx: int) -> int`

Binds a local variable with inferred struct index `sidx`, returning its slot index or `-1`.

### `add_local(ctx: EmitState, off: int, ln: int) -> int`

Binds an untyped local variable, returning its slot index or `-1`.

### `find_const(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up a module constant index matching `src[off..off+ln]`, or `-1`.

### `find_fn(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up a module function index matching `src[off..off+ln]`, or `-1`.

### `find_fn_code_off(ctx: EmitState, src: bytes, name: bytes) -> int`

Looks up a compiled module function named `name` and returns its code offset, or `-1`.

### `parse_source_ast(src: bytes) -> buf`

Tokenizes and parses Terrane S-expression source into a flat AST buffer.

- Given `len(src) <= 4194303`

### `find_struct(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up a struct declaration index matching `src[off..off+ln]`, or `-1`.

### `find_enum(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up an enum declaration index matching `src[off..off+ln]`, or `-1`.

### `resolve_field_idx(ctx: EmitState, src: bytes, sidx: int, off: int, ln: int) -> int`

Resolves a field index inside struct `sidx` (or across all structs when `sidx < 0`).

### `resolve_variant_idx(ctx: EmitState, src: bytes, eidx: int, off: int, ln: int) -> int`

Resolves a global variant index inside enum `eidx` (or across all enums when `eidx < 0`).

### `infer_expr_struct(ctx: EmitState, src: bytes, ast: buf, n: int) -> int`

Infers the struct index produced by expression node `n`, or `-1`.

### `bind_fn_params(ctx: EmitState, src: bytes, ast: buf, params_n: int) -> int`

Binds function parameters into `ctx.tables` and returns the parameter count.

### `collect_module_items(ctx: EmitState, src: bytes, ast: buf, mod_node: int) -> unit`

Registers top-level `struct`, `enum`, `const`, and `fn` declarations from `mod_node`.

### `resolve_switch_key(ctx: EmitState, src: bytes, off: int, ln: int, res: buf) -> bool`

Resolves a `switch` case key (literal or integer constant) into `res[1]`.

- Given `len(res) >= 2`

### `analyze_reachability(ctx: EmitState, src: bytes, ast: buf, prune_fns: bool) -> unit`

Computes reachable functions (seeded at `main` when `prune_fns` is `true`, or all module
functions when `prune_fns` is `false` for Wasm AOT harnesses) and records the exact set of
referenced OS/DB runtime stub slots in `OFF_RT_USED`.

### `is_fn_reachable(ctx: EmitState, fidx: int) -> bool`

Returns `true` iff function `fidx` was marked reachable by `analyze_reachability`.

### `is_rt_used(ctx: EmitState, slot: int) -> bool`

Returns `true` iff runtime stub `slot` (`0..127`) is required by `_start` or a reachable function.
