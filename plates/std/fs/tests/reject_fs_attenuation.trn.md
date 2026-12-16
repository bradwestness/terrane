# std/fs/tests/reject_fs_attenuation

Negative capability-attenuation test: importing `std (allow: alloc)` must reject calling `std/fs/file`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Expect Failure
- Stage: `dependencies`
- Contains: `std/fs`

## Tests

### `try_read_without_fs() -> bytes`

Attempts to call `std/fs/file::read_bytes` without `fs` permission.
