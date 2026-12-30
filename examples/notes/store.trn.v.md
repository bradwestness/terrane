# notes/store

SQLite 3.55.0 persistence layer for `examples/notes` built on `ext/sqlite/db`, handling schema
migration, parameterized CRUD (`create_note`, `toggle_pin`, `delete_note`, `count_notes`),
filtered Pave HTML list rendering (`render_notes_list`), and JSON API export (`notes_json`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)
- `ext/pave` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, io, fs`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `open_notes_db(db_dir: bytes) -> ext/sqlite/db::SqliteDb`

Opens (or creates) `notes.db` inside sandboxed directory `db_dir` and ensures the `notes` table
schema exists.

- Unchecked: `example application I/O or stateful demo handler`

### `create_note(db: ext/sqlite/db::SqliteDb, title: bytes, body: bytes, tag: bytes) -> int`

Inserts a new note using parameterized bindings (`?1`, `?2`, `?3`) and returns its `rowid`
(`> 0`), or `0` if `title` is blank or insert fails.

- Unchecked: `example application I/O or stateful demo handler`

### `toggle_pin(db: ext/sqlite/db::SqliteDb, id: int) -> bool`

Flips the `pinned` flag on note `id`.

- Unchecked: `example application I/O or stateful demo handler`

### `delete_note(db: ext/sqlite/db::SqliteDb, id: int) -> bool`

Deletes note `id` from SQLite.

- Unchecked: `example application I/O or stateful demo handler`

### `count_notes(db: ext/sqlite/db::SqliteDb) -> int`

Returns the total number of notes stored in `db`.

- Unchecked: `example application I/O or stateful demo handler`

### `notes_json(db: ext/sqlite/db::SqliteDb) -> bytes`

Returns all notes ordered by `pinned DESC, id DESC` as a JSON array.

- Unchecked: `example application I/O or stateful demo handler`

### `list_notes(db: ext/sqlite/db::SqliteDb, query: bytes) -> notes/models::NoteItemList`

Queries notes (optionally filtered by `query` across `title`, `body`, and `tag`) ordered by
`pinned DESC, id DESC` into a typed `NoteItemList` synthesized from `## Models`.

- Unchecked: `example application I/O or stateful demo handler`

### `render_notes_list(db: ext/sqlite/db::SqliteDb, query: bytes) -> bytes`

Queries notes via `list_notes` and renders the typed `notes/views/notes_list` Tarmac partial HTML
using `@each (note in notes)`.

- Unchecked: `example application I/O or stateful demo handler`
