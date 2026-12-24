# ffi/rocksdb

Capability-gated dynamic C FFI binding to RocksDB's official C API (`rocksdb/c.h`: `librocksdb.so`
on Linux, `librocksdb.dylib` on macOS, `rocksdb.dll` on Windows) built on `ffi/cabi`. Supports
embedded LSM-tree key-value `rocksdb_open`, `rocksdb_put`, `rocksdb_get`, `rocksdb_delete`, and
`rocksdb_close` with automatic C `errptr` extraction and `rocksdb_free` cleanup.

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `RocksDb`: `len(syms) == 12`

## Behavior

### `rocksdb_has_error(err_msg: bytes) -> bool`
Returns `true` iff `err_msg` is non-empty.
- Returns `result == (len(err_msg) > 0)`

| err_msg | returns |
| --- | --- |
| "" | false |
| "IO error" | true |

### `rocksdb_open_lib(lib_path: bytes, dir_path: bytes, create_if_missing: bool) -> RocksDb`
Loads `librocksdb` (auto-probing `librocksdb.so`, `librocksdb.dylib`, `rocksdb.dll` when `lib_path`
is empty), configures `rocksdb_options_set_create_if_missing`, opens `dir_path`, and allocates
reusable default read/write option handles.
- Given `len(lib_path) <= 4096 and len(dir_path) <= 4096`
- Unchecked: `dynamic C FFI librocksdb boundary`

### `rocksdb_open(dir_path: bytes, create_if_missing: bool) -> RocksDb`
Opens a RocksDB database at `dir_path` using the auto-discovered `librocksdb` shared library.
- Given `len(dir_path) <= 4096`
- Unchecked: `dynamic C FFI librocksdb boundary`

### `rocksdb_is_open(r: RocksDb) -> bool`
Returns `true` iff `r` holds an open `rocksdb_t*` handle.
- Unchecked: `inspects FFI handle fields on RocksDb`

### `rocksdb_put(r: RocksDb, key: bytes, val: bytes) -> bytes`
Writes `(key, val)` via `rocksdb_put` (7-argument C ABI call), returning `""` on success or the
extracted RocksDB error message on failure.
- Given `len(key) <= 1048576 and len(val) <= 16777216`
- Unchecked: `dynamic C FFI librocksdb boundary`

### `rocksdb_get(r: RocksDb, key: bytes) -> bytes`
Reads `key` via `rocksdb_get`, returning the copied `bytes` value (freeing the RocksDB-allocated
buffer via `rocksdb_free`) or `""` if not found or on error.
- Given `len(key) <= 1048576`
- Unchecked: `dynamic C FFI librocksdb boundary`

### `rocksdb_delete(r: RocksDb, key: bytes) -> bytes`
Deletes `key` via `rocksdb_delete`, returning `""` on success or the extracted error message.
- Given `len(key) <= 1048576`
- Unchecked: `dynamic C FFI librocksdb boundary`

### `rocksdb_close(r: RocksDb) -> unit`
Destroys option handles, closes `rocksdb_t*`, and unloads `librocksdb`.
- Unchecked: `dynamic C FFI librocksdb boundary`
