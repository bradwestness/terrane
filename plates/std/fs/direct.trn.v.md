# std/fs/direct

Native direct positional and vectored file I/O primitives (`open_flags`, `open_direct`,
`open_rw_direct`, `open_ro_direct`, `preallocate`, `pwrite`, `pwritev2`, `pread`, `fdatasync`,
`close_fd`) backed by `fs.open_direct`, `fs.close_fd`, `fs.fallocate`, `fs.pwritev`, `fs.pread`,
and `fs.fdatasync` across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`).

Designed to compose zero-copy with `std/fs/log_arena` (`arena_as_view` returns a 4 KB-aligned
DMA buffer on all native targets, and `std/fs/log_arena` provides `is_aligned_4k` / `align_up_4k`).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `open_flags(creat: bool, trunc: bool, direct: bool, rdonly: bool) -> int`

Composes a portable `fs.open_direct` flag bitmask from `FLAG_CREAT` (`1`), `FLAG_TRUNC` (`2`),
`FLAG_DIRECT` (`4`), and `FLAG_RDONLY` (`8`).

- Returns `result >= 0 and result <= 15`

| creat | trunc | direct | rdonly | returns |
| --- | --- | --- | --- | --- |
| false | false | false | false | 0 |
| true | false | true | false | 5 |
| true | true | true | false | 7 |
| false | false | true | true | 12 |
| true | true | true | true | 15 |

### `open_direct(path: bytes, flags: int) -> int`

Opens `path` with the bitmask `flags` (`0..=15`) using `O_DIRECT` (Linux, falling back cleanly
on filesystems like `tmpfs`/`overlayfs` that reject `O_DIRECT`), `F_NOCACHE` (macOS), or
`FILE_FLAG_NO_BUFFERING` (Windows). Returns a native file descriptor/handle `>= 0` on success
or `-1` on invalid arguments or OS error.

- Returns `result >= -1`

### `open_rw_direct(path: bytes, trunc: bool) -> int`

Opens or creates `path` read-write with direct I/O enabled (`FLAG_CREAT | FLAG_DIRECT`, plus
`FLAG_TRUNC` when `trunc` is `true`). Returns a native file descriptor `>= 0` or `-1` on error.

- Returns `result >= -1`

### `open_ro_direct(path: bytes) -> int`

Opens an existing file at `path` read-only with direct I/O enabled (`FLAG_DIRECT | FLAG_RDONLY`).
Returns a native file descriptor `>= 0` or `-1` on error.

- Returns `result >= -1`

### `preallocate(fd: int, size_bytes: int) -> bool`

Pre-allocates `size_bytes > 0` contiguous bytes of storage for open descriptor `fd` via
`fallocate` (Linux, with `ftruncate` fallback), `F_PREALLOCATE + ftruncate` (macOS), or
`SetFilePointerEx + SetEndOfFile` (Windows). Returns `true` on success or `false` on error.

### `pwrite(fd: int, offset: int, data: bytes) -> int`

Writes `data` at explicit byte `offset >= 0` on `fd` without mutating any shared kernel file
cursor. Returns bytes written (`>= 0`) or `-1` on error.

- Returns `result >= -1`

### `pwritev2(fd: int, offset: int, b0: bytes, b1: bytes) -> int`

Gathers and writes two buffers (`b0` followed immediately by `b1`) at explicit byte `offset >= 0`
on `fd` via a single positional vectored `pwritev` syscall on Linux (or back-to-back positional
writes on macOS/Windows). Returns total bytes written (`>= 0`) or `-1` on error.

- Returns `result >= -1`

### `pread(fd: int, offset: int, max_len: int) -> bytes`

Reads up to `max_len` bytes (`1..=4194304`) starting at byte `offset >= 0` on `fd` into a
4 KB-aligned DMA-compatible `bytes` buffer without mutating any shared kernel file cursor.
Returns empty bytes on EOF or error.

- Returns `len(result) >= 0`

### `fdatasync(fd: int) -> bool`

Flushes modified file data for `fd` to durable storage via `fdatasync` (Linux), `F_FULLFSYNC`
with `fsync` fallback (macOS), or `FlushFileBuffers` (Windows).

### `close_fd(fd: int) -> bool`

Closes an open native file descriptor/handle `fd` returned by `open_direct`.
