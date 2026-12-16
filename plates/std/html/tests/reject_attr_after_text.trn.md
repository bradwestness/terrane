# std/html/tests/reject_attr_after_text

Negative proof test asserting Z3 statically rejects calling `html_attr` after `html_text` has already closed the start tag (`in_open_tag == 0`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `precondition`

## Tests

### `bad_attr_order() -> bytes`

Opens `<p>`, writes text (closing `<p>`), then illegally attempts to call `html_attr`.
