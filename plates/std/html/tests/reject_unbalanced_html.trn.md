# std/html/tests/reject_unbalanced_html

Negative proof test asserting Z3 statically rejects calling `html_finish` while an opened HTML tag remains unclosed (`depth > 0`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `precondition`

## Tests

### `unbalanced_div() -> bytes`

Opens `<div>` and `<p>`, closes only `<p>`, and calls `html_finish` with `depth == 1`.
