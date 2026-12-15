# std/fs/file

Capability-confined virtual filesystem primitives (`exists`, `read_bytes`, `write_bytes`, `delete`, `read_or_default`, `write_and_verify`, `copy_file`, `append_line`) backed by deterministic `SimFs` (`env.fs.*`) with automatic path-traversal rejection.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: none)

## Topology
```mermaid
flowchart LR
    file["std/fs/file"] -->|none| std_core["std/core"]
```

## Limits
- Wasm size: <= 3 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked

## Functions

### `exists(path: bytes) -> bool`

Returns `true` if a file exists at `path` in the virtual filesystem, or `false` if missing or if `path` is invalid / escapes the sandbox.

- Param `path`: Relative virtual path (e.g. `"config/app.toml"`).

#### Examples
| path | returns |
| --- | --- |
| "missing.txt" | false |
| "../etc/passwd" | false |
| "/etc/passwd" | false |

### `read_bytes(path: bytes) -> bytes`

Reads the entire byte contents of `path` into guest linear memory, returning an empty slice if missing or invalid.

- Param `path`: Relative virtual path.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| path | returns |
| --- | --- |
| "missing.txt" | "" |
| "../escape" | "" |

### `write_bytes(path: bytes, data: bytes) -> bool`

Writes `data` to `path` in the virtual filesystem, returning `true` on success or `false` if `path` is invalid or the filesystem is read-only.

- Param `path`: Relative virtual path.
- Param `data`: Payload bytes to store.

#### Examples
| path | data | returns |
| --- | --- | --- |
| "notes/hello.txt" | "hi" | true |
| "../escape.txt" | "no" | false |
| "/abs.txt" | "no" | false |
| "" | "no" | false |

### `delete(path: bytes) -> bool`

Deletes the file at `path`, returning `true` iff a file was present and removed.

- Param `path`: Relative virtual path.

#### Examples
| path | returns |
| --- | --- |
| "missing.txt" | false |
| "../escape" | false |

### `read_or_default(path: bytes, fallback: bytes) -> bytes`

Returns the contents of `path` if it exists in the virtual filesystem, otherwise returns `fallback`.

- Param `path`: Relative virtual path.
- Param `fallback`: Fallback byte slice returned when `path` does not exist.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| path | fallback | returns |
| --- | --- | --- |
| "missing.conf" | "default=1" | "default=1" |
| "../escape" | "safe" | "safe" |

### `write_and_verify(path: bytes, data: bytes) -> bool`

Writes `data` to `path`, reads it back from the virtual filesystem, and returns `true` iff the write succeeded and the read-back bytes match `data` exactly.

- Param `path`: Relative virtual path.
- Param `data`: Payload bytes to write and verify.

#### Examples
| path | data | returns |
| --- | --- | --- |
| "state/ok.txt" | "terrane-v1" | true |
| "empty.bin" | "" | true |
| "../bad.txt" | "nope" | false |

### `copy_file(src: bytes, dst: bytes) -> bool`

Copies the file at `src` to `dst` if `src` exists, returning `true` iff `src` existed and was written to `dst`.

- Param `src`: Source virtual path.
- Param `dst`: Destination virtual path.

#### Examples
| src | dst | returns |
| --- | --- | --- |
| "missing.txt" | "out.txt" | false |

### `append_line(path: bytes, line: bytes) -> bool`

Appends `line` followed by a newline (`\n`) to `path` (creating the file if absent) using zero-overhead `copy_bytes`, returning `true` on success.

- Param `path`: Target virtual path.
- Param `line`: Line payload without trailing newline.

#### Examples
| path | line | returns |
| --- | --- | --- |
| "logs/events.log" | "boot ok" | true |
| "../bad.log" | "nope" | false |
