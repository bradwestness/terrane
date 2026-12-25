# std/fs/file

Capability-confined virtual filesystem primitives (`exists`, `read_bytes`, `write_bytes`, `delete`, `rename`, `write_atomic`, `list_files`, `read_or_default`, `write_and_verify`, `copy_file`, `append_line`) backed by deterministic `SimFs` (`env.fs.*`) with automatic path-traversal rejection.

## Dependencies
- `std/core` (allow: `pure`)

## Topology
```mermaid
flowchart LR
    file["std/fs/file"] -->|pure| std_core["std/core"]
```

## Limits
- Wasm size: <= 3 KB

## Guidance
- Capability-confined file I/O (`Only: alloc, fs`); for large HTTP static file streaming prefer `ext/http/app::res_static_file` or `ext/http/server::sendfile_all` (kernel zero-copy) instead of reading entire files into RAM.

## Behavior

### `exists(path: bytes) -> bool`

Returns `true` if a file exists at `path` in the virtual filesystem, or `false` if missing or if `path` is invalid / escapes the sandbox.

- Param `path`: Relative virtual path (e.g. `"config/app.toml"`).

| path | returns |
| --- | --- |
| "missing.txt" | false |
| "../etc/passwd" | false |
| "/etc/passwd" | false |

### `read_bytes(path: bytes) -> bytes`

Reads the entire byte contents of `path` into guest linear memory, returning an empty slice if missing or invalid.

- Param `path`: Relative virtual path.

- Returns `len(result) >= 0`

| path | returns |
| --- | --- |
| "missing.txt" | "" |
| "../escape" | "" |

### `write_bytes(path: bytes, data: bytes) -> bool`

Writes `data` to `path` in the virtual filesystem, returning `true` on success or `false` if `path` is invalid or the filesystem is read-only.

- Param `path`: Relative virtual path.
- Param `data`: Payload bytes to store.

| path | data | returns |
| --- | --- | --- |
| "notes/hello.txt" | "hi" | true |
| "../escape.txt" | "no" | false |
| "/abs.txt" | "no" | false |
| "" | "no" | false |

### `delete(path: bytes) -> bool`

Deletes the file at `path`, returning `true` iff a file was present and removed.

- Param `path`: Relative virtual path.

| path | returns |
| --- | --- |
| "missing.txt" | false |
| "../escape" | false |

### `list_files(prefix: bytes) -> bytes`

Lists all non-symlink files in the virtual filesystem under `prefix` (or all files when `prefix` is empty), sorted lexicographically and separated by `\n`. Returns empty bytes if `prefix` is invalid or escapes the sandbox.

- Param `prefix`: Optional relative directory prefix (e.g. `"plates"`, `"plates/"`, or `""`; a single trailing `/` is normalized).

- Returns `len(result) >= 0`

| prefix | returns |
| --- | --- |
| "" | "" |
| "../etc" | "" |
| "/etc" | "" |

### `read_or_default(path: bytes, fallback: bytes) -> bytes`

Returns the contents of `path` if it exists in the virtual filesystem, otherwise returns `fallback`.

- Param `path`: Relative virtual path.
- Param `fallback`: Fallback byte slice returned when `path` does not exist.

- Returns `len(result) >= 0`

| path | fallback | returns |
| --- | --- | --- |
| "missing.conf" | "default=1" | "default=1" |
| "../escape" | "safe" | "safe" |

### `write_and_verify(path: bytes, data: bytes) -> bool`

Writes `data` to `path`, reads it back from the virtual filesystem, and returns `true` iff the write succeeded and the read-back bytes match `data` exactly.

- Param `path`: Relative virtual path.
- Param `data`: Payload bytes to write and verify.

| path | data | returns |
| --- | --- | --- |
| "state/ok.txt" | "terrane-v1" | true |
| "empty.bin" | "" | true |
| "../bad.txt" | "nope" | false |

### `copy_file(src: bytes, dst: bytes) -> bool`

Copies the file at `src` to `dst` if `src` exists, returning `true` iff `src` existed and was written to `dst`.

- Param `src`: Source virtual path.
- Param `dst`: Destination virtual path.

| src | dst | returns |
| --- | --- | --- |
| "missing.txt" | "out.txt" | false |

### `append_line(path: bytes, line: bytes) -> bool`

Appends `line` followed by a newline (`\n`) to `path` (creating the file if absent) using zero-overhead `copy_bytes`, returning `true` on success.

- Param `path`: Target virtual path.
- Param `line`: Line payload without trailing newline.

| path | line | returns |
| --- | --- | --- |
| "logs/events.log" | "boot ok" | true |
| "../bad.log" | "nope" | false |

### `rename(src: bytes, dst: bytes) -> bool`

Atomically renames or replaces the file at `src` to `dst`, returning `true` on success or `false` if `src` is missing or either path is invalid / escapes the sandbox.

- Param `src`: Source virtual path.
- Param `dst`: Destination virtual path.

| src | dst | returns |
| --- | --- | --- |
| "missing.txt" | "dst.txt" | false |
| "../escape.txt" | "dst.txt" | false |
| "a.txt" | "../escape.txt" | false |

### `write_atomic(path: bytes, data: bytes) -> bool`

Writes `data` to a sibling temporary path `<path>.tmp` and atomically renames it to `path`, cleaning up the temporary file if renaming fails. Rejects empty paths, paths longer than `1019` bytes, or invalid / sandbox-escaping paths.

- Param `path`: Target virtual path.
- Param `data`: Payload bytes to store atomically.

| path | data | returns |
| --- | --- | --- |
| "state/db.dat" | "v1" | true |
| "../escape.dat" | "no" | false |
| "" | "no" | false |
