# std/tests/reject_private_helper

Negative visibility test: calling an internal helper (`std/core/parse::hex_nibble`) that is
not exported in `std/core/parse.trn.v.md` must be rejected by the Plate linker.

## Permissions
- Only: `pure`

## Dependencies
- `std/core` (allow: `pure`)

## Expect Failure
- Stage: `dependencies`
- Contains: `private`

## Tests

### `call_private_helper(b: int) -> int`

Attempts to invoke private helper `std/core/parse::hex_nibble`.
