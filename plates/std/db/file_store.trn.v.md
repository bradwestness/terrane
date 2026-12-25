# std/db/file_store

Crash-safe, binary-safe durable file-backed key-value store (`has`, `get`, `get_or_default`,
`put`, `delete`, `list_prefix`, `count_prefix`) plus pure in-memory TLV frame codecs
(`buf_has`, `buf_get`, `buf_put`, `buf_delete`, `buf_list_prefix`, `buf_count_prefix`).
Stores entries in a length-prefixed `"TKV1"` binary frame (`[u32_le klen][key][u32_le vlen][val]...`)
and commits every mutation atomically via `std/fs/file::write_atomic` (`<path>.tmp` + OS `fs.rename`).

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Topology
```mermaid
flowchart LR
    file_store["std/db/file_store"] -->|pure| std_core["std/core"]
    file_store -->|alloc| std_alloc["std/alloc"]
    file_store -->|alloc, fs| std_fs["std/fs"]
```

## Limits
- Wasm size: <= 10 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Guidance
- Simple flat-file KV store; for production TTL caching prefer `ext/storage/cache`, for crash-safe WAL KV prefer `ext/storage/wal_kv`, and for relational queries prefer `ext/sqlite` or `ext/postgres`.

## Behavior

### `buf_has(raw: bytes, key: bytes) -> bool`

Returns `true` iff `raw` is a valid `"TKV1"` buffer containing an entry for `key`.

| raw | key | returns |
| --- | --- | --- |
| "" | "k" | false |
| "BAD1" | "k" | false |

### `buf_get(raw: bytes, key: bytes) -> bytes`

Returns the value associated with `key` inside `"TKV1"` buffer `raw`, or empty bytes (`""`) if absent or invalid.

- Returns `len(result) >= 0`

| raw | key | returns |
| --- | --- | --- |
| "" | "k" | "" |

### `buf_put(raw: bytes, key: bytes, value: bytes) -> bytes`

Returns a new `"TKV1"` buffer with `key -> value` inserted or replaced (updating in place if `key` already existed; returning empty bytes only if `key` is empty).

- Returns `len(result) >= 0`

### `buf_delete(raw: bytes, key: bytes) -> bytes`

Returns a new `"TKV1"` buffer with any entry matching `key` removed.

- Returns `len(result) >= 0`

### `buf_list_prefix(raw: bytes, prefix: bytes) -> bytes`

Returns all keys in `"TKV1"` buffer `raw` starting with `prefix`, separated by `\n` (no trailing newline).

- Returns `len(result) >= 0`

### `buf_count_prefix(raw: bytes, prefix: bytes) -> int`

Returns the count of keys in `"TKV1"` buffer `raw` starting with `prefix`.

- Returns `result >= 0`

| raw | prefix | returns |
| --- | --- | --- |
| "" | "todo:" | 0 |

### `has(path: bytes, key: bytes) -> bool`

Returns `true` iff durable store file `path` exists and contains `key`.

### `get(path: bytes, key: bytes) -> bytes`

Reads the value stored under `key` in durable store file `path`, or empty bytes (`""`) if absent.

- Returns `len(result) >= 0`

### `get_or_default(path: bytes, key: bytes, fallback: bytes) -> bytes`

Returns the value stored under `key` in `path` if present, otherwise returns a copy of `fallback`.

- Returns `len(result) >= 0`

### `put(path: bytes, key: bytes, value: bytes) -> bool`

Atomically inserts or updates `key -> value` in durable store file `path` using `std/fs/file::write_atomic`, returning `true` on success or `false` if `key` or `path` is empty/invalid.

### `delete(path: bytes, key: bytes) -> bool`

Removes `key` from durable store file `path` atomically via `std/fs/file::write_atomic`, returning `true` iff `key` existed and the updated store was committed.

### `list_prefix(path: bytes, prefix: bytes) -> bytes`

Lists all keys in durable store file `path` starting with `prefix`, separated by `\n` (empty bytes if none).

- Returns `len(result) >= 0`

### `count_prefix(path: bytes, prefix: bytes) -> int`

Returns the number of keys in durable store file `path` starting with `prefix`.

- Returns `result >= 0`
