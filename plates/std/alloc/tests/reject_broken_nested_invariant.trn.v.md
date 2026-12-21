# std/alloc/tests/reject_broken_nested_invariant

Negative proof test asserting Z3 rejects a function returning a wrapper struct whose nested
`std/alloc/str_buf::StrBuf` field violates `StrBuf`'s inherited `## Invariants` (`0 <= count <= len(data)`),
even though the wrapper struct declares zero `## Invariants` of its own.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `postcondition`

## Tests

### `test_trigger() -> bool`

Constructs a `BadWrapper` with a corrupted nested `StrBuf` (`count = -1`).
