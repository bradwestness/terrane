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
