# std/fs/batch

High-level batched and interleaved file I/O pit-of-success helpers (`FileBatch`,
`read_files_batch`, `read_ranges_batch`, `write_ranges_batch`) backed automatically by Linux
kernel `io_uring` (submitting up to 64 concurrent file or range operations per single
`io_uring_enter` syscall) with transparent fallback to portable `std/fs/direct` (`pread`/`pwrite`)
and `fs.read_bytes` on macOS, Windows, restricted Linux seccomp kernels, and WebAssembly.

## Constants
- `MAX_BATCH_FILES = 256`
- `URING_WAVE_MAX = 64`
- `URING_SLOT_BYTES = 65536`
- `MAX_BATCH_TOTAL = 67108864`

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Use `read_files_batch` instead of sequential `std/fs/file::read_bytes` loops whenever loading `>= 2` files (config directories, multi-file modules, static assets): it interleaves up to 64 file reads per `io_uring_enter` on Linux with zero truncation on large files and automatic fallback on macOS/Windows/Wasm.
- Use `read_ranges_batch` and `write_ranges_batch` for multi-page or multi-chunk positional I/O on an open `std/fs/direct` descriptor so reads/writes and optional `fdatasync` amortize kernel transitions automatically.

## Invariants
- `FileBatch`: `0 <= count <= 256 and len(offsets) >= count and len(lens) >= count`

## Behavior

### `read_files_batch(paths_nl: bytes) -> FileBatch`

Reads up to `256` newline-delimited file paths (`\n`, ignoring trailing `\r` and blank lines) into
a single packed `FileBatch`. When `>= 2` paths are supplied on Linux with kernel `io_uring`,
opens descriptors read-only and submits up to `64` concurrent `IORING_OP_READ` ops per single
`io_uring_enter` syscall (falling back per-file to `fs.read_bytes` for files `>= 64 KiB` so large
files are never truncated). Falls back transparently to `fs.read_bytes` on macOS, Windows,
restricted Linux kernels, and Wasm. Missing or unreadable files record `len == -1`
(`batch_file_ok == false`).

- Unchecked: `performs live OS filesystem and Linux io_uring batch reads; covered by FileBatch invariant and native integration tests`

### `read_ranges_batch(fd: int, offsets: buf, lens: buf, count: int) -> FileBatch`

Reads up to `256` positional `(offsets[i], lens[i])` byte ranges from an open `std/fs/direct`
descriptor `fd` in batched `io_uring` waves of up to `64` ops (falling back transparently to
`std/fs/direct::pread` on non-uring hosts). Invalid or failed ranges record `len == -1`.

- Unchecked: `performs live OS positional/io_uring reads on native file descriptor; covered by FileBatch invariant and native integration tests`

### `write_ranges_batch(fd: int, offsets: buf, data: bytes, data_offs: buf, lens: buf, count: int, sync: bool) -> int`

Writes up to `255` positional slices `data[data_offs[i] .. data_offs[i] + lens[i]]` to `offsets[i]`
on open descriptor `fd` in a single `io_uring` batch (with an optional linked `fdatasync` when
`sync` is `true`, and transparent `std/fs/direct` fallback on non-uring hosts). Returns total
bytes written (`>= 0`) if all writes (and optional `fdatasync`) succeeded, or `-1` on error.

- Returns `result >= -1 and ((fd < 0 or count < 0 or count > 255) implies result == -1)`

### `batch_file_count(fb: FileBatch) -> int`

Returns the number of file/range slots in `fb` (`0..=256`).

- Returns `result == fb.count and 0 <= result <= 256`

### `batch_file_ok(fb: FileBatch, idx: int) -> bool`

Returns `true` iff `0 <= idx < fb.count` and slot `idx` succeeded (`len >= 0`).

- Unchecked: `pure accessor over FileBatch.lens checked against FileBatch invariant`

### `batch_file_len(fb: FileBatch, idx: int) -> int`

Returns the byte length of slot `idx` (`>= 0`) on success, or `-1` if out of bounds or failed.

- Returns `result >= -1 and ((idx < 0 or idx >= fb.count) implies result == -1)`

### `batch_file_slice(fb: FileBatch, idx: int) -> bytes`

Returns a zero-copy `bytes` subslice of `fb.data` for slot `idx`, or empty bytes if `!batch_file_ok`.

- Unchecked: `zero-copy subslice accessor over FileBatch.data verified by bounds checks and native integration tests`

### `batch_used_uring(fb: FileBatch) -> bool`

Returns `true` iff the batch executed via Linux kernel `io_uring`.

- Unchecked: `pure accessor returning FileBatch.used_uring flag`
