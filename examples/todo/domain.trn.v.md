# todo/domain

Z3-verified Todo domain model, durable file-backed CRUD (`add_todo`, `get_todo`, `toggle_todo`,
`delete_todo`, `list_todos_json`, `list_todo_ids`, `stats_json`), and JSON serialization backed
by crash-safe `std/db/file_store`, `std/text/str`, `std/json`, and `std/time/clock`.

## Permissions
- Only: `alloc, fs, clock`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/db` (allow: `alloc, fs`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `is_valid_title(title: bytes) -> bool`

Returns `true` iff `title` (after trimming leading/trailing ASCII whitespace) has length `1..=200`
and contains no ASCII control bytes (`< 0x20` or `0x7F`).

| title | returns |
| --- | --- |
| "Buy milk" | true |
| "  Ship v0.9  " | true |
| "" | false |
| "   \t\n" | false |
| "bad\x07bell" | false |

### `todo_key(id: int) -> bytes`

Returns the durable store key `"todo:<id>"` for positive `id`, or `""` when `id <= 0`.

- Returns `len(result) >= 0`

| id | returns |
| --- | --- |
| 1 | "todo:1" |
| 42 | "todo:42" |
| 0 | "" |
| -5 | "" |

### `format_todo_json(id: int, title: bytes, done: bool, created_at: bytes) -> bytes`

Serializes a Todo item to compact JSON `{"id":<id>,"title":"...","done":<bool>,"created_at":"..."}`
via `std/json/builder`.

- Returns `len(result) >= 2`

| id | title | done | created_at | returns |
| --- | --- | --- | --- | --- |
| 1 | "Buy milk" | false | "2026-01-01T00:00:00Z" | "{\"id\":1,\"title\":\"Buy milk\",\"done\":false,\"created_at\":\"2026-01-01T00:00:00Z\"}" |
| 2 | "Ship \"v1\"" | true | "2026-01-01T00:00:00Z" | "{\"id\":2,\"title\":\"Ship \\\"v1\\\"\",\"done\":true,\"created_at\":\"2026-01-01T00:00:00Z\"}" |

### `add_todo(db_path: bytes, raw_title: bytes) -> bytes`

Trims and validates `raw_title`, allocates the next monotonic ID in `db_path` (`meta:next_id`),
timestamps with UTC ISO-8601 via `std/time/clock::now_ms`, persists atomically via
`std/db/file_store::put`, and returns the serialized todo JSON (or `""` if invalid or write fails).

- Returns `len(result) >= 0`

### `get_todo(db_path: bytes, id: int) -> bytes`

Reads the serialized JSON for `todo:<id>` from `db_path`, or `""` if missing or `id <= 0`.

- Returns `len(result) >= 0`

### `toggle_todo(db_path: bytes, id: int) -> bytes`

Toggles `done` on `todo:<id>` in `db_path`, persists atomically, and returns the updated todo JSON
(or `""` if `todo:<id>` does not exist).

- Returns `len(result) >= 0`

### `delete_todo(db_path: bytes, id: int) -> bool`

Deletes `todo:<id>` from `db_path` atomically, returning `true` iff the item existed and was removed.

### `list_todo_ids(db_path: bytes, filter: bytes) -> bytes`

Returns newline-delimited decimal IDs of todos in `db_path` matching `filter` (`"open"`, `"done"`,
or any other value for all).

- Returns `len(result) >= 0`

### `list_todos_json(db_path: bytes, filter: bytes) -> bytes`

Returns a compact JSON array of todos in `db_path` matching `filter` (`"open"`, `"done"`, or all).

- Returns `len(result) >= 2`

### `stats_json(db_path: bytes) -> bytes`

Returns `{"total":<n>,"open":<o>,"done":<d>}` for all todos stored in `db_path`.

- Returns `len(result) >= 20`
