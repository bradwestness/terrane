# ext/pave/tests/reject_pave_attr_after_text

Negative diamond-dependency proof test asserting Z3 statically rejects calling `ext/pave/attrs::pave_post`
after `std/html/builder::html_text` closed the start tag (`in_open_tag == 0`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)

## Expect Failure
- Stage: `proof`
- Contains: `precondition`

## Tests

### `bad_pave_attr_order() -> bytes`

Opens `<form>`, writes text, then attempts to attach `pave-post`.
