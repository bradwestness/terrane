# std/async/tests/reject_unlocked_mutex

Negative proof test asserting Z3 statically rejects calling `mutex_set_locked` without holding the lock.

## Permissions
- Only: `alloc, async`

## Dependencies
- `std/async` (allow: `alloc, async`)

## Expect Failure
- Stage: `proof`
- Contains: `precondition`

## Tests

### `racy_write() -> int`

Attempts to mutate an `AsyncMutexI64` without acquiring ownership first.
