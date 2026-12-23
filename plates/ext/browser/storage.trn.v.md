# ext/browser/storage

Pure-Terrane, Z3-verified browser storage and cross-tab APIs (`Only: alloc, dom`) lowered over
`ext/browser/js`: `localStorage`, `sessionStorage`, IndexedDB, Origin Private File System (OPFS,
direct raw `bytes` with zero base64), window `Cache` API, `BroadcastChannel`, and Web Locks.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `local_get(key: bytes) -> bytes`
Reads `window.localStorage.getItem(key)` (returns `""` if absent or unavailable).
- Unchecked: `browser localStorage host FFI`

### `local_set(key: bytes, val: bytes) -> bool`
Writes `window.localStorage.setItem(key, val)` (`false` on quota/unavailable error).
- Unchecked: `browser localStorage host FFI`

### `local_remove(key: bytes) -> unit`
Removes `key` from `window.localStorage`.
- Unchecked: `browser localStorage host FFI`

### `local_clear() -> unit`
Clears all keys from `window.localStorage`.
- Unchecked: `browser localStorage host FFI`

### `local_len() -> int`
Returns `window.localStorage.length` (`0` if unavailable).
- Unchecked: `browser localStorage host FFI`

### `session_get(key: bytes) -> bytes`
Reads `window.sessionStorage.getItem(key)` (returns `""` if absent or unavailable).
- Unchecked: `browser sessionStorage host FFI`

### `session_set(key: bytes, val: bytes) -> bool`
Writes `window.sessionStorage.setItem(key, val)` (`false` on quota/unavailable error).
- Unchecked: `browser sessionStorage host FFI`

### `session_remove(key: bytes) -> unit`
Removes `key` from `window.sessionStorage`.
- Unchecked: `browser sessionStorage host FFI`

### `session_clear() -> unit`
Clears all keys from `window.sessionStorage`.
- Unchecked: `browser sessionStorage host FFI`

### `idb_open(db_name: bytes, version: int, store_name: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Opens IndexedDB `db_name` at `version`, creates object store `store_name` during `onupgradeneeded`
if absent, and delivers the live `IDBDatabase` handle (`> 0`) or `0` on failure to `cb`.
- Unchecked: `browser IndexedDB host FFI`

### `idb_put(db: int, store_name: bytes, key: bytes, val: bytes, cb: ext/browser/js::TextCallback) -> bool`
Stores `(key, val)` in IndexedDB object store `store_name`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser IndexedDB host FFI`

### `idb_get(db: int, store_name: bytes, key: bytes, cb: ext/browser/js::TextCallback) -> bool`
Reads `key` from IndexedDB object store `store_name`, delivering its string value (or `""`) to `cb`.
- Unchecked: `browser IndexedDB host FFI`

### `idb_delete(db: int, store_name: bytes, key: bytes, cb: ext/browser/js::TextCallback) -> bool`
Deletes `key` from IndexedDB object store `store_name`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser IndexedDB host FFI`

### `idb_close(db: int) -> unit`
Closes `IDBDatabase` handle `db` and reclaims the JS handle.
- Unchecked: `browser IndexedDB host FFI`

### `opfs_write(filename: bytes, data: bytes, cb: ext/browser/js::TextCallback) -> bool`
Writes raw `data` directly to `filename` in the Origin Private File System (`navigator.storage.getDirectory()`)
via `createWritable()` with zero base64 encoding, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser OPFS host FFI`

### `opfs_read(filename: bytes, cb: ext/browser/js::BytesCallback) -> bool`
Reads raw bytes from `filename` in the Origin Private File System directly via `ArrayBuffer`,
delivering the raw `bytes` (or empty bytes on error) to `cb`.
- Unchecked: `browser OPFS host FFI`

### `opfs_remove(filename: bytes, cb: ext/browser/js::TextCallback) -> bool`
Removes `filename` from the Origin Private File System, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser OPFS host FFI`

### `cache_put(cache_name: bytes, url: bytes, body: bytes, content_type: bytes, cb: ext/browser/js::TextCallback) -> bool`
Stores a `Response(body, { headers: { "Content-Type": content_type } })` under `url` in Cache
Storage `cache_name`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser Cache API host FFI`

### `cache_match(cache_name: bytes, url: bytes, cb: ext/browser/js::TextCallback) -> bool`
Looks up `url` in Cache Storage `cache_name` and delivers its response text (or `""` on miss) to `cb`.
- Unchecked: `browser Cache API host FFI`

### `cache_delete(cache_name: bytes, url: bytes, cb: ext/browser/js::TextCallback) -> bool`
Deletes `url` from Cache Storage `cache_name`, delivering `"1"` if deleted or `"0"` otherwise to `cb`.
- Unchecked: `browser Cache API host FFI`

### `bc_open(channel_name: bytes) -> int`
Opens a cross-tab `BroadcastChannel(channel_name)` and returns its live handle (`0` if unsupported).
- Unchecked: `browser BroadcastChannel host FFI`

### `bc_post(ch: int, msg: bytes) -> bool`
Broadcasts UTF-8 text `msg` on `BroadcastChannel` handle `ch`.
- Unchecked: `browser BroadcastChannel host FFI`

### `bc_on_message(ch: int, cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb` to incoming messages on `BroadcastChannel` handle `ch`.
- Unchecked: `browser BroadcastChannel host FFI`

### `bc_close(ch: int) -> unit`
Closes `BroadcastChannel` handle `ch` and reclaims its JS handle.
- Unchecked: `browser BroadcastChannel host FFI`

### `lock_request(name: bytes, cb: ext/browser/js::TextCallback) -> bool`
Acquires exclusive Web Lock `name` via `navigator.locks.request(name, ...)` and invokes `cb(name)`
while holding the lock (`false` if Web Locks are unsupported).
- Unchecked: `browser Web Locks host FFI`
