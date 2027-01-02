# native/common/state

Shared codegen state (`EmitState`), AST accessors, symbol/type/const/function collectors,
patchable machine-code buffer helpers, relocation recorders, and literal parsers for all
target-isolated native backends.

## Constants
- `MAX_CODE = 6291456`
- `MAX_RO = 1048576`
- `MAX_FNS = 4096`
- `MAX_CONSTS = 2048`
- `MAX_LOCALS = 256`
- `MAX_RELOCS = 49152`
- `MAX_LOOP_DEPTH = 8`
- `MAX_LOOP_PATCHES = 128`
- `MAX_RECUR = 64`
- `MAX_STRUCTS = 256`
- `MAX_FIELDS = 2048`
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
- `OFF_FIELD = 235776`
- `OFF_ENUM = 243968`
- `OFF_VAR = 244224`
- `OFF_IAT_REL = 246272`
- `OFF_FN_REACH = 250368`
- `OFF_RT_USED = 254464`
- `OFF_RO_HASH = 254592`
- `RO_HASH_CAP = 8192`
- `OFF_RO_DESC = 262784`
- `MAX_RO_DESCS = 8192`
- `OFF_SLOT_REG = 270976`
- `OFF_PIN_NAME = 271232`
- `OFF_FN_LEAF = 271296`
- `OFF_FTYPE = 275392`
- `MAX_FTYPES = 128`
- `FTYPE_SID_BASE = 1000`
- `OFF_LINE_META = 278520`
- `OFF_REG_SCRATCH = 286784`
- `OFF_LINE_CKPT = 291136`
- `OFF_LINE_MAP = 278528`
- `MAX_LINE_ENTRIES = 8192`
- `OFF_FN_HASH = 299328`
- `OFF_CONST_HASH = 307520`
- `OFF_STRUCT_HASH = 311616`
- `OFF_VAR_HASH = 312128`
- `OFF_REG_HASH = 313152`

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
- `EmitState`: `len(st) == 192 and len(code) == 6291456 and len(ro) == 1048576 and len(tables) == 313280`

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

### `try_parse_f64_bits(src: bytes, off: int, ln: int, res: buf) -> bool`

Parses a decimal floating-point literal (containing `.` or `e`/`E`) at `src[off..off+ln]` into its exact IEEE-754 binary64 bit pattern stored in `res[1]`.

- Given `len(res) >= 2`

### `float_binop_code(src: bytes, off: int, ln: int) -> int`

Maps a binary `f64` intrinsic name (`fadd`..`fge`) to its canonical code `1..12`, or `0` otherwise.

- Returns `0 <= result <= 12`

### `float_unop_code(src: bytes, off: int, ln: int) -> int`

Maps a unary `f64` intrinsic name (`fabs`..`f64_from_bits`) to its canonical code `1..10`, or `0` otherwise.

- Returns `0 <= result <= 10`

### `simd_op_code(src: bytes, off: int, ln: int) -> int`

Maps a 128-bit SIMD intrinsic name (`simd_xor_bytes`..`simd_dot_f64`) to its canonical code `1..8`, or `0` otherwise.

- Returns `0 <= result <= 8`

| src | off | ln | returns |
| --- | --- | --- | --- |
| "simd_xor_bytes" | 0 | 14 | 1 |
| "simd_find_u8" | 0 | 12 | 6 |
| "simd_dot_f64" | 0 | 12 | 8 |
| "add" | 0 | 3 | 0 |

### `intern_str_lit(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Decodes and hash-deduplicates a quoted string literal inside `ctx.ro` prefixed by an 8-byte-aligned
16-byte `{len, ptr}` descriptor, returning `(desc_off << 32) | desc_idx` or `-1`.

### `build_patched_rodata(ctx: EmitState, ro_base_va: int) -> bytes`

Returns a copy of `ctx.ro[0..ro_pos]` with every static string descriptor's `ptr` word patched to
`ro_base_va + desc_off + 16` for fixed-VA ELF64/PE64 executables.

- Given `0 <= ro_base_va <= 1000000000000`
- Returns `len(result) <= 1048576`

### `append_pie_ro_index(ctx: EmitState) -> int`

Appends a 4-byte-aligned `u32_le[ro_desc_cnt]` table of descriptor offsets to `ctx.ro` for PIE
startup initialization (macOS ARM64), returning the table's offset inside `ctx.ro` or `-1`.

### `append_panic_symtab(ctx: EmitState, src: bytes) -> int`

Appends an 8-byte-aligned position-independent `.rodata` symbol table (`TRNSYMT1` magic, entry
count, `[start_off, end_off, name_rel_off, name_len]` entries, and packed UTF-8 function names)
for all compiled functions so `sys.panic` prints human-readable stack backtraces on `stderr`,
returning the table's offset inside `ctx.ro` or `-1`.

### `record_line_off(ctx: EmitState, src: bytes, src_off: int) -> unit`

Records a `(code_off, src_line)` PC-to-line mapping entry in `ctx.tables[OFF_LINE_MAP..]` for
byte offset `src_off` in `src`, deduplicating consecutive identical line numbers and code offsets.

- Unchecked: `mutates EmitState line map table in-place during codegen`

### `append_line_table(ctx: EmitState, src: bytes) -> int`

Appends an 8-byte-aligned `.rodata` source line table (`TRNLINE1` magic, `u32` entry count, `u32`
file-label length, `(u32 code_off, u32 line)` pairs, and UTF-8 `<module>.trn` label) for DWARF v4
emission and `terrane symbolize`, recording its offset in `ctx.st[159]` and returning it or `-1`.

- Returns `-1 <= result <= 1048576`
- Unchecked: `appends TRNLINE1 table into EmitState.ro (verified end-to-end via DWARF and terrane symbolize)`

### `resolve_bytes_const(ctx: EmitState, src: bytes, ci: int) -> int`

Lazily interns and caches `bytes` constant `ci` into `ctx.ro`, returning `(desc_off << 32) | desc_idx` or `-1` so unused `bytes` constants occupy zero `.rodata` bytes.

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

- Given `len(src) <= 8388607`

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

### `local_slot_reg(ctx: EmitState, slot: int) -> int`

Returns the pinned hardware register index (`0..14`) for local `slot`, or `-1` when stored on
the stack frame.

### `bind_local_reg_if_pinned(ctx: EmitState, src: bytes, slot: int, off: int, ln: int) -> unit`

Assigns local `slot` to its planned hardware register in `OFF_SLOT_REG` if `src[off..off+ln]`
was selected by `native/common/regalloc::plan_fn_reg_locals`.

### `find_ftype(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up a registered `(fn_type ...)` index (`0..MAX_FTYPES-1`) by name slice, or `-1`.

### `find_type_sid(ctx: EmitState, src: bytes, off: int, ln: int) -> int`

Looks up a nominal type ID (`0..255` for structs, `1000..1127` for `fn_type`s, or `-1`).
