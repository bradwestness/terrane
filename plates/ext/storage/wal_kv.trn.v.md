# ext/storage/wal_kv

Crash-safe, Castagnoli CRC-32C checksummed, 4 KB block-aligned append-only WAL key-value store
built over `std/fs/log_arena` with `scan_log_recovery` torn-tail safety and atomic log compaction.

WAL record payload layout inside `"TLA1"` frames (`stream_id = 1` for `PUT`, `stream_id = 2` for `DELETE`):
- `PUT`: `[klen: u16_le][key][vlen: u32_le][val]`
- `DELETE`: `[klen: u16_le][key]`

## Constants
- `OP_PUT = 1`
- `OP_DELETE = 2`

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Crash-safe 4 KB-aligned Castagnoli CRC-32C append-only WAL KV store (`Only: alloc, fs`) with automatic torn-tail recovery.

## Behavior

### `wal_encode_put(key: bytes, value: bytes) -> bytes`

Encodes a `PUT` record payload `[u16_le klen][key][u32_le vlen][value]` (clamping key to `65535 B`
and value to `1048500 B`).

### `wal_encode_delete(key: bytes) -> bytes`

Encodes a `DELETE` record payload `[u16_le klen][key]`.

### `wal_replay_get(log_bytes: bytes, key: bytes) -> WalLookup`

Scans a 4 KB-aligned WAL image via `std/fs/log_arena::scan_log_recovery` up to its CRC-32C
`committed_watermark`, replaying all valid `PUT`/`DELETE` frames in order and returning
`WalLookup { found, value, committed_watermark, valid_frames }`.

### `wal_kv_put(path: bytes, key: bytes, value: bytes) -> bool`

Appends a CRC-32C checksummed 4 KB-aligned `PUT` block for `(key, value)` onto WAL file `path`
and persists atomically via temp-write + `fs.rename`.

### `wal_kv_delete(path: bytes, key: bytes) -> bool`

Appends a CRC-32C checksummed 4 KB-aligned `DELETE` tombstone block for `key` onto WAL file `path`.

### `wal_kv_get(path: bytes, key: bytes) -> WalLookup`

Reads WAL file `path` and replays committed CRC-32C frames up to `committed_watermark` to resolve
the latest value of `key`.

### `wal_open(path: bytes) -> WalKv`

Opens a persistent `WalKv` handle on `path`, replaying all committed CRC-32C frames once (`O(N)`)
into an in-memory `StrMapI64` index and opening a positional file descriptor for `O(1)` appends.
- Returns `result.watermark >= 0 and result.valid_frames >= 0`
- Unchecked: `opens stateful WalKv handle with in-memory StrMapI64 index; covered by storage tests`

### `wal_put(kv: WalKv, key: bytes, value: bytes) -> bool`

Appends a CRC-32C checksummed 4 KB-aligned `PUT` block at `kv.watermark` via positional `pwrite` +
`fdatasync` (`O(1)` amortized I/O) and updates the in-memory index in `O(1)`.
- Unchecked: `appends 4 KB WAL block and updates StrMapI64 index; covered by storage tests`

### `wal_delete(kv: WalKv, key: bytes) -> bool`

Appends a CRC-32C checksummed 4 KB-aligned `DELETE` tombstone block at `kv.watermark` in `O(1)`
and marks `key` deleted in the in-memory index.
- Unchecked: `appends 4 KB WAL tombstone and updates StrMapI64 index; covered by storage tests`

### `wal_get(kv: WalKv, key: bytes) -> WalLookup`

Resolves `key` directly from `kv`'s in-memory `StrMapI64` index in `O(1)` without re-reading disk.
- Returns `result.committed_watermark >= 0 and result.valid_frames >= 0`
- Unchecked: `O(1) StrMapI64 lookup against open WalKv handle`

### `wal_close(kv: WalKv) -> bool`

Flushes and closes the underlying positional file descriptor of `kv` (idempotent).
- Unchecked: `closes OS file descriptor on WalKv handle`
