# std/alloc/tests/reject_broken_internal_invariant

Negative proof test asserting Z3 rejects a private internal helper that breaks an inherited
dependency `## Invariants` contract (`StrBuf: 0 <= count <= len(data)`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `postcondition`

## Tests

### `test_trigger() -> bool`

Allocates a `StrBuf` and passes it to a private helper that sets `count = -1`.
