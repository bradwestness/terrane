# integration/ffi/embedded_db/main

Real-library integration suite exercising `ffi/sqlite`, `ffi/lmdb`, `ffi/duckdb`, and `ffi/rocksdb`
against real installed shared libraries (`libsqlite3.so.0` / `winsqlite3.dll`, `liblmdb.so`,
`libduckdb.so`, `librocksdb.so`).

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `ffi/sqlite` (allow: `alloc, ffi`)
- `ffi/lmdb` (allow: `alloc, ffi`)
- `ffi/duckdb` (allow: `alloc, ffi`)
- `ffi/rocksdb` (allow: `alloc, ffi`)

## Behavior

### `main() -> int`
Runs live real-library CRUD, ACID rollback, and `ext/cel/sql` parameterized query tests against
SQLite, LMDB, DuckDB, and RocksDB under `--dir <work_dir>` (default `/tmp/trn_ffi_db`), failing
non-zero if any required library fails or returns wrong data.
- Unchecked: `live real-library FFI embedded database integration suite`
