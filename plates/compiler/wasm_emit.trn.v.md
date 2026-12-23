# compiler/wasm_emit

Direct WebAssembly 1.0/2.0 binary encoder supporting up to 1024 `const` declarations, 256 structs (2048 struct fields), 64 enums (256 variants), 128 first-class function types (`fn_type`), zero-allocation function references (`fn_ref`), capturing closures (`closure`), indirect invocation (`call_fn` lowered to Wasm Table 0 exported as `__indirect_function_table`, Element section 9, and `call_indirect`), hexadecimal literals, short-circuiting `(and ...)`, `(or ...)`, and `(implies ...)` boolean control flow, arena-backed structs and zero-allocation WebAssembly 2.0 multi-value scalar value structs (`1..=8` scalar fields, non-nested, non-`mut`-param), bulk `memory.copy`, checked bump allocation with dynamic `memory.grow`, unit and payload enums, nested exhaustive `match`, flat multi-way integer `(switch expr (case K ...) [(default ...)])` lowered to Wasm `br_table` (`0x0E`) on dense spans (`<= 256`) with sparse fallback, lexical block-scoped local shadowing, run-length-encoded Wasm local declarations, hoisted `i32` handle base pointers for `buf`/`bytes`/struct locals, constant-index `memarg` offset folding, fail-closed dead-function tree-shaking of unreachable `::`-qualified dependency functions (pruning their dead code, strings, closures, and host imports while exporting only root module functions), automatic runtime `(req ...)` precondition entry-guard wrappers on exported root functions (with zero overhead on Z3-proved internal calls), fail-closed section/function buffer overflow detection (never emitting truncated WebAssembly), and structured `async` concurrency (`scope`, `join`, `race`, `async.sleep_ms`, `async.yield`). Consumes `(src: bytes, ast: buf)` from `compiler/sexpr_lexer` and `compiler/sexpr_parser` and emits a validated `.wasm` binary (`bytes`).

## Limits
- Wasm size: <= 88 KB
- Fuel: <= 10,000

## Behavior

### `emit_module(src: bytes, ast: buf) -> bytes`

Compiles a parsed Terrane module directly into a validated WebAssembly 1.0/2.0 binary module, decoding string literal escapes (`\n`, `\r`, `\t`, `\0`, `\\`, `\"`, and `\xHH`).

### `type_wcode(h: int, length: int) -> int`

Maps a hashed Terrane IR value type name to its WebAssembly binary type encoding byte (`0x7F` i32, `0x7E` i64, `0` unit).

| h | length | returns |
| --- | --- | --- |
| 12098786307 | 3 | 127 |
| 1584926307339 | 4 | 127 |
| 1584969003129 | 4 | 0 |
| 12098786702 | 3 | 126 |

### `binop_opcode(h: int, length: int, lhs_wtype: int) -> int`

Maps a hashed Terrane binary operator and operand WebAssembly value type to its Wasm opcode byte.

| h | length | lhs_wtype | returns |
| --- | --- | --- | --- |
| 12098655488 | 3 | 126 | 124 |
| 12098966611 | 3 | 126 | 125 |
| 12098863655 | 3 | 126 | 126 |
| 92356685 | 2 | 126 | 81 |
| 92356685 | 2 | 127 | 70 |
