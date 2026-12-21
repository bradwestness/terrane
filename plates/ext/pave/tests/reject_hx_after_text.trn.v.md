# ext/pave/tests/reject_hx_after_text

Negative diamond-dependency proof test asserting Z3 statically rejects calling `ext/pave/attrs::hx_post`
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

### `bad_hx_order() -> bytes`

Opens `<form>`, writes text, then attempts to attach `hx-post`.
