# std/alloc/tests/reject_use_after_free

Negative static ownership test asserting `ir_checker` rejects reading from an OS-heap-backed `buf`
after `(host mem.free_buf b)` consumes `b` linearly (`E0201` use-after-move/free).

## Permissions
- Only: `alloc`

## Expect Failure
- Stage: `proof`
- Contains: `E0201`

## Tests

### `test_trigger() -> bool`

Allocates a heap `buf`, frees it, and attempts to read index `0`.
