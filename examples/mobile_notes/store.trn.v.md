# mobile_notes/store

Persistent SQLite 3.55.0 storage layer for **Pave Mobile Notes** backed by `ext/pave/storage`
(`$PAVE_DATA_DIR`, Android `filesDir`, or OS-canonical app data directory), `ext/sqlite/db`,
and `ext/sqlite/migrate` (WAL mode, SHA-256-checksummed versioned migrations, WAL checkpoint on
`MOBILE_EVENT_PAUSE`, and truncate+close on exit).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/pave` (allow: `alloc, io, fs`)
- `ext/sqlite` (allow: `alloc, io, fs`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `open_mobile_db() -> ext/sqlite/db::SqliteDb`
Ensures the persistent app data directory (`ext/pave/storage::ensure_app_data_dir`), opens
`notes.db`, configures WAL + `busy_timeout`, and runs versioned schema migration `1`.
- Unchecked: `opens file-backed SQLite database in persistent app data directory`

### `load_state(db: ext/sqlite/db::SqliteDb, store: mobile_notes/core::NoteStore, dev_state: mobile_notes/core::DeviceState) -> unit`
Hydrates `store` and `dev_state` (`photo_url`, `gps_text`) from SQLite, or seeds starter notes
into SQLite on initial launch.
- Unchecked: `reads persisted notes and metadata rows from SQLite into NoteStore and DeviceState`

### `save_state(db: ext/sqlite/db::SqliteDb, store: mobile_notes/core::NoteStore, dev_state: mobile_notes/core::DeviceState) -> bool`
Atomically persists all notes and durable device metadata (`photo_url`, `gps_text`) inside a
`BEGIN IMMEDIATE ... COMMIT` transaction.
- Unchecked: `writes NoteStore and DeviceState atomically to SQLite`

### `on_pause(db: ext/sqlite/db::SqliteDb) -> bool`
Checkpoints WAL frames (`PRAGMA wal_checkpoint(PASSIVE)`) when Android/iOS backgrounds the app.
- Unchecked: `checkpoints SQLite WAL on mobile pause lifecycle event`

### `on_shutdown(db: ext/sqlite/db::SqliteDb) -> bool`
Truncates WAL (`PRAGMA wal_checkpoint(TRUNCATE)`) and cleanly closes `db`.
- Unchecked: `truncates SQLite WAL and closes database cleanly on shutdown`
