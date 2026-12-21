# std/alloc/tests/cross_plate_invariants_suite

Native test suite verifying cross-plate qualified `ns::Type` export signatures and automatic
propagation of dependency `## Invariants` onto both exported functions and private internal helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `append_bang(sb: std/alloc/str_buf::StrBuf) -> unit`

Appends `'!'` to an imported `StrBuf` without repeating `StrBuf`'s invariant.

### `test_cross_plate_append() -> bool`

Calls both the exported cross-plate function and a private helper taking `std/alloc/str_buf::StrBuf`.

### `test_auto_loop_invariant_preservation() -> bool`

Mutates an imported `std/alloc/str_buf::StrBuf` inside a `while` loop (and a nested `while` loop) via `str_buf_push_u8` without repeating `StrBuf`'s invariant in any `(inv ...)` clause, then calls `str_buf_finish` after the loop.

### `test_mut_buf_len_preserved_across_helpers() -> bool`

Mutates `buf` and `bytes` buffers through private helpers (directly, inside `if`/`else`, and inside a `while` loop) without manual `(ens (ge (len ...) ...))` postconditions, then verifies subsequent preconditions relying on preserved buffer lengths.

### `append_wrapped_bang(w: BufWrapper) -> unit`

Appends `'!'` to `w.buf` on a wrapper struct declaring zero `## Invariants` of its own, relying on automatic nested invariant propagation from `std/alloc/str_buf::StrBuf`.

### `test_nested_struct_invariants() -> bool`

Exercises 1-level (`BufWrapper { buf: StrBuf }`) and 2-level (`OuterWrapper { wrap: BufWrapper }`) wrapper structs with zero manual invariants across exports, private helpers, conditional `if` branches, and `while` loops.
