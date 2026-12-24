# ffi/lmdb

Capability-gated dynamic C FFI binding to the system LMDB (`liblmdb`) memory-mapped transactional
key-value engine (`liblmdb.so.0` / `liblmdb.so` on Linux, `liblmdb.dylib` on macOS, `lmdb.dll` on
Windows) built on `ffi/cabi`. Supports ACID write/read transactions (`MDB_txn`), single-shot
`lmdb_put`/`lmdb_get`/`lmdb_del` convenience helpers, and `mdb_strerror` diagnostics.

## Constants
- `MDB_SUCCESS = 0`
- `MDB_NOTFOUND = -30798`
- `MDB_NOSUBDIR = 16384`
- `MDB_RDONLY = 131072`
- `MDB_CREATE = 262144`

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
- `LmdbEnv`: `len(syms) == 14`

## Behavior

### `lmdb_rc_ok(rc: int) -> bool`
Returns `true` iff `rc == MDB_SUCCESS` (`0`).
- Returns `result == (rc == 0)`

| rc | returns |
| --- | --- |
| 0 | true |
| -30798 | false |
| 2 | false |

### `lmdb_rc_notfound(rc: int) -> bool`
Returns `true` iff `rc == MDB_NOTFOUND` (`-30798`).
- Returns `result == (rc == -30798)`

| rc | returns |
| --- | --- |
| -30798 | true |
| 0 | false |

### `lmdb_open_lib(lib_path: bytes, dir_path: bytes, map_size: int, flags: int) -> LmdbEnv`
Loads `liblmdb` (auto-probing `liblmdb.so.0`, `liblmdb.so.0.0.0`, `liblmdb.dylib`, `lmdb.dll` when
`lib_path` is empty), creates an `MDB_env`, configures `map_size` (default `16 MiB` if `<= 0`),
opens `dir_path`, and opens the unnamed default DBI.
- Given `len(lib_path) <= 4096 and len(dir_path) <= 4096`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_open(dir_path: bytes, map_size: int) -> LmdbEnv`
Opens an LMDB environment at `dir_path` using the auto-discovered `liblmdb` shared library.
- Given `len(dir_path) <= 4096`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_is_open(e: LmdbEnv) -> bool`
Returns `true` iff `e` holds a valid `liblmdb` handle and open `MDB_env*`.
- Unchecked: `inspects FFI handle fields on LmdbEnv`

### `lmdb_strerror(e: LmdbEnv, rc: int) -> bytes`
Returns the human-readable LMDB error description for `rc` via `mdb_strerror`.
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_begin(e: LmdbEnv, flags: int) -> int`
Begins an LMDB transaction (`flags = 0` for read-write, `MDB_RDONLY` for read-only), returning
a non-zero `MDB_txn*` pointer or `0` on failure.
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_commit(e: LmdbEnv, txn: int) -> int`
Commits transaction `txn`, returning `MDB_SUCCESS` (`0`) on success.
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_abort(e: LmdbEnv, txn: int) -> unit`
Aborts transaction `txn`.
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_put(e: LmdbEnv, txn: int, key: bytes, val: bytes) -> int`
Writes `(key, val)` inside an active write transaction `txn`, returning `MDB_SUCCESS` (`0`) on success.
- Given `len(key) > 0 and len(key) <= 511 and len(val) <= 16777216`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_get(e: LmdbEnv, txn: int, key: bytes) -> bytes`
Reads `key` inside transaction `txn`, returning a copied `bytes` value or `""` if not found.
- Given `len(key) > 0 and len(key) <= 511`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_txn_del(e: LmdbEnv, txn: int, key: bytes) -> int`
Deletes `key` inside write transaction `txn`, returning `MDB_SUCCESS` (`0`) or `MDB_NOTFOUND`.
- Given `len(key) > 0 and len(key) <= 511`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_put(e: LmdbEnv, key: bytes, val: bytes) -> int`
Atomically writes `(key, val)` in a single committed write transaction.
- Given `len(key) > 0 and len(key) <= 511 and len(val) <= 16777216`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_get(e: LmdbEnv, key: bytes) -> bytes`
Reads `key` in a read-only transaction, returning a copied `bytes` value or `""` if not found.
- Given `len(key) > 0 and len(key) <= 511`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_del(e: LmdbEnv, key: bytes) -> int`
Atomically deletes `key` in a committed write transaction.
- Given `len(key) > 0 and len(key) <= 511`
- Unchecked: `dynamic C FFI liblmdb boundary`

### `lmdb_close(e: LmdbEnv) -> unit`
Closes the `MDB_env*` handle and unloads `liblmdb`.
- Unchecked: `dynamic C FFI liblmdb boundary`
