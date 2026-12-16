# std/db/tests/reject_db_attenuation

Negative capability-attenuation test: importing `std (allow: alloc)` must reject calling `std/db/store`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Expect Failure
- Stage: `dependencies`
- Contains: `std/db`

## Tests

### `try_get_without_db() -> bytes`

Attempts to call `std/db/store::get` without `db` permission.
