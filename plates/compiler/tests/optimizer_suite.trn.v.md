# compiler/tests/optimizer_suite

Native Terrane anti-regression test suite mechanically verifying both `compiler/ir_opt`
(constant folding, algebraic identities, power-of-two strength reduction, constant branch
folding, 2-level pure leaf & `if`-condition inlining, non-escaping struct scalarization,
escaping struct safety, and `(req ...)` preservation) and `compiler/wasm_emit`
(constant-index `memarg` offset folding and hoisted `i32` handle base pointers).

## Permissions
- Only: `alloc`

## Dependencies
- `compiler` (allow: `alloc`)
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_const_fold_and_strength_reduce() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` propagates constants and immutable `let` bindings, folds constant arithmetic and branches, simplifies algebraic identities, and strength-reduces power-of-two multiplication `(mul n 16)` to `(shl n 4)`.

### `test_two_level_leaf_inlining() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` performs bottom-up 2-level pure leaf helper inlining and single-expression `if`-condition inlining inside callers while keeping exported helper definitions intact.

### `test_struct_sra_and_escape_safety() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` fully scalarizes non-escaping local value structs (`<= 8` fields) with zero `(new ...)` / `(get ...)` / `(set_field ...)` remaining, while preserving `(new ...)` for escaping structs returned to callers.

### `test_req_guard_preserved() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` preserves `(req ...)` preconditions verbatim on exported functions.

### `test_wasm_emit_memarg_folding() -> bool`

Verifies that `compiler/wasm_emit::emit_module` folds constant non-negative buffer indices directly into WebAssembly `i64.load align=3 offset=32` (`0x29 0x03 0x20`) and `i64.store align=3 offset=24` (`0x37 0x03 0x18`) memargs.

### `test_wasm_emit_base_ptr_hoisting() -> bool`

Verifies that `compiler/wasm_emit::emit_module` hoists the `(handle >> 32) as i32` (`0x42 0x20 0x88 0xA7`) base pointer extraction for a hot multi-load `buf` local once in the function prologue rather than repeating it on every dereference.

### `test_wasm_emit_pure_multivalue_struct() -> bool`

Verifies that `compiler/wasm_emit::emit_module` lowers a pure 2-field scalar struct (`Point2D`) to a WebAssembly 2.0 multi-value signature (`0x60 0x04 0x7E 0x7E 0x7E 0x7E 0x02 0x7E 0x7E`) with zero linear memory section (`memory` export absent).

### `test_switch_br_table_emission() -> bool`

Verifies that `compiler/wasm_emit::emit_module` lowers dense integer `(switch ...)` statements (including negative keys and holes) to WebAssembly `br_table` (`0x0E`) preceded by `i32.wrap_i64` (`0xA7`).

### `test_switch_const_scrutinee_folding() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` folds a `(switch ...)` with a constant scrutinee directly into its matching arm body, eliminating the `(switch ...)` form completely.

### `test_ir_opt_multiform_do_nary_bool_and_float_literals() -> bool`

Verifies that `compiler/ir_opt::optimize_ir` preserves all forms inside multi-form `(do e1 e2 ...)`, evaluates N-ary `(or ...)`/`(and ...)` accurately past the second operand, and never misparses `f64` literals (`1.5`, `3.75`) as integers.
