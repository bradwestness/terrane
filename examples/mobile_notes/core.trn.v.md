# mobile_notes/core

Pure, Z3-verified (`Only: alloc`) mobile notes state store with bounded capacity (`0..=32` notes),
line-safe title sanitization, toggle/delete mutations, plain-text share formatting, and safe
action index parsing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Invariants
- `NoteStore`: `0 <= count <= 32`

## Behavior

### `notes_store_new() -> NoteStore`
Creates a new `NoteStore` pre-seeded with two starter notes (`count == 2`).
- Returns `result.count == 2`

### `notes_store_clear(store: NoteStore) -> unit`
Clears all notes from `store` (`store.count == 0`) before hydrating persisted rows from SQLite.
- Returns `store.count == 0`

### `notes_append_loaded(store: NoteStore, done: bool, title: bytes) -> bool`
Appends a persisted note row (`done` flag + sanitized `title`) into `store` while `store.count < 32`.
- Given `len(title) <= 256`
- Returns `(result implies store.count == old(store.count) + 1) and (not result implies store.count == old(store.count)) and store.count <= 32`
- Unchecked: `rejects empty sanitized titles`

### `notes_count(store: NoteStore) -> int`
Returns the current number of notes (`0..=32`).
- Returns `result == store.count and 0 <= result <= 32`

### `notes_open_count(store: NoteStore) -> int`
Returns the number of incomplete notes (`0..=store.count`).
- Returns `0 <= result <= store.count`
- Unchecked: `counts open ('0'-prefixed) note records inside packed store.raw`

### `notes_title_at(store: NoteStore, idx: int) -> bytes`
Returns the title of note `idx` (or empty bytes if `idx` is out of range).
- Given `0 <= idx <= 32`
- Returns `len(result) <= 120`
- Unchecked: `slices title line from packed store.raw`

### `notes_is_done_at(store: NoteStore, idx: int) -> bool`
Returns `true` iff note `idx` exists and is marked done.
- Given `0 <= idx <= 32`
- Unchecked: `inspects packed note done flag at idx`

### `notes_add(store: NoteStore, title: bytes) -> bool`
Sanitizes control/newline bytes from `title` (truncating to 120 bytes) and appends a new open note
if non-empty and `store.count < 32`.
- Given `len(title) <= 256`
- Returns `(result implies store.count == old(store.count) + 1) and (not result implies store.count == old(store.count)) and store.count <= 32`
- Unchecked: `rejects empty or whitespace-only titles`

### `notes_toggle(store: NoteStore, idx: int) -> bool`
Toggles the done flag of note `idx` when `0 <= idx < store.count`.
- Given `0 <= idx <= 32`
- Returns `result == (idx < store.count) and store.count == old(store.count)`

### `notes_delete(store: NoteStore, idx: int) -> bool`
Deletes note `idx` when `0 <= idx < store.count`, decrementing `store.count` by 1.
- Given `0 <= idx <= 32`
- Returns `result == (idx < old(store.count)) and (result implies store.count == old(store.count) - 1) and (not result implies store.count == old(store.count))`

### `notes_summary_text(store: NoteStore) -> bytes`
Formats a compact status badge string such as `"2 open / 2 total"`.
- Returns `1 <= len(result) <= 64`
- Unchecked: `formats open/total note count summary string`

### `notes_share_summary(store: NoteStore) -> bytes`
Formats all notes as a plain-text checklist (`"[ ] Title\n[x] Done\n"`) for native OS sharing.
- Returns `len(result) <= 4096`
- Unchecked: `formats plain-text note checklist from packed store.raw`

### `parse_small_index(raw: bytes) -> int`
Parses a non-negative decimal note index `0..=31` from an action payload (returning `-1` on invalid input).
- Given `len(raw) <= 32`
- Returns `-1 <= result <= 31`

| raw | returns |
| --- | --- |
| "0" | 0 |
| "7" | 7 |
| "31" | 31 |
| "32" | -1 |
| "" | -1 |
| "abc" | -1 |

### `device_state_new() -> DeviceState`
Creates initial mobile device UI state (`Portrait`, `Online`, sensor stopped, no photo/notice).
- Unchecked: `constructs default DeviceState record`

### `format_tilt_text(x_milli: int, y_milli: int) -> bytes`
Formats fixed-point accelerometer milli-g values cleanly as `"Tilt X:<x> Y:<y> mg"`.
- Given `-100000 <= x_milli <= 100000 and -100000 <= y_milli <= 100000`
- Returns `len(result) >= 8`

| x_milli | y_milli | returns |
| --- | --- | --- |
| -1250 | 9810 | "Tilt X:-1250 Y:9810 mg" |
| 0 | 0 | "Tilt X:0 Y:0 mg" |

### `format_perm_notice(perm_name: bytes) -> bytes`
Formats a user-friendly permission-denied fallback banner for `perm_name`.
- Given `len(perm_name) <= 64`
- Returns `len(result) >= 16`

| perm_name | returns |
| --- | --- |
| "camera" | "Permission denied: camera (enable in Settings)" |
| "" | "Permission denied (enable in Settings)" |
