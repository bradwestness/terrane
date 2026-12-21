# ext/storage/tests/storage_suite

Native Terrane unit tests for `ext/storage/wal_kv` covering Castagnoli CRC-32C framed WAL `PUT`,
overwrite, `DELETE` tombstones, and torn-tail corruption recovery up to `committed_watermark`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc`)
- `ext/storage` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_wal_kv_put_overwrite_delete_and_torn_tail_recovery() -> bool`

Appends multiple 4 KB CRC-32C WAL blocks (`PUT`, overwrite, `DELETE`), corrupts a trailing block
to simulate a crash mid-write, and verifies `wal_replay_get` recovers every committed key accurately
while ignoring the corrupted tail.
