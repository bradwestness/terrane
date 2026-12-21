# std/proc/tests/reject_proc_attenuation

Negative capability-attenuation test: importing `std (allow: alloc, fs)` must reject calling `std/proc/cmd`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)

## Expect Failure
- Stage: `dependencies`
- Contains: `std/proc`

## Tests

### `try_spawn_without_proc() -> int`

Attempts to call `std/proc/cmd::spawn_inherit` with `fs` permission only (no `proc`).
