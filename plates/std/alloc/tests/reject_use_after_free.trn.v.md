# std/alloc/tests/reject_use_after_free

Negative proof test asserting Z3 statically rejects reading from an OS-heap-backed `buf`
after `(host mem.free_buf b)` invalidates its length to `0`.

## Permissions
- Only: `alloc`

## Expect Failure
- Stage: `proof`
- Contains: `buf_bounds`

## Tests

### `test_trigger() -> bool`

Allocates a heap `buf`, frees it, and attempts to read index `0`.
