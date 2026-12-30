# notes/tests/notes_suite

Pure-Terrane `Only: alloc` test suite for `examples/notes` exercising declarative `## Models`
(`CreateNote`, `NoteItem`), typed Tarmac views (`@each (note in notes)`, `@error`, `@invalid`),
and `ext/pave/dom` CSS-selector DOM assertions (`html_select_count`, `html_select_text`,
`html_select_attr`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/pave` (allow: `alloc`)
- `notes` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_notes_models_and_sticky_form() -> bool`

Verifies `CreateNote` form binding/validation (`bind_CreateNote_form`), sticky form rendering with
`@invalid`/`@error` ARIA attributes, and clean valid binding using `ext/pave/dom` CSS selectors.

### `test_notes_typed_list_and_xss_escaping() -> bool`

Verifies typed `NoteItem[]` `@each` list rendering, empty-state rendering (`len(notes) == 0`),
pinned state styling, `pave-post` URL attributes, and HTML/XSS auto-escaping using `ext/pave/dom`
CSS selectors.
