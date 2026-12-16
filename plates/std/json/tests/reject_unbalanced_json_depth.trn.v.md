# std/json/tests/reject_unbalanced_json_depth

Negative proof test asserting Z3 statically rejects an unbalanced `JsonBuilder` that leaves a nested array unclosed while claiming `depth == 0`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/json` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `assert`

## Tests

### `unbalanced_doc() -> bytes`

Opens an object and nested array, forgets `json_end_array`, and falsely asserts `b.depth == 0`.
