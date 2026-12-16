# std/tests/reject_pure_calling_alloc

Negative capability-attenuation test: a module importing `std (allow: pure)` must be
statically rejected when calling an `alloc` function from `std/alloc`.

## Permissions
- Only: `pure`

## Dependencies
- `std` (allow: `pure`)

## Expect Failure
- Stage: `dependencies`
- Contains: `capability`

## Tests

### `bad_alloc_call() -> int`

Attempts to call `std/alloc/str_buf::str_buf_new` under `allow: pure`.
