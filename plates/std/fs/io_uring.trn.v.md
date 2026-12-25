# std/fs/io_uring

Z3-verified batched asynchronous I/O ring (`IoRing`, `IoBatch`) backed by raw-syscall Linux
`io_uring` (`io_uring_setup`, `IORING_REGISTER_BUFFERS` zero-copy DMA, `io_uring_enter` with
`IORING_OP_WRITE_FIXED`, `IORING_OP_READ_FIXED`, `IORING_OP_WRITE`, `IORING_OP_READ`,
`IORING_OP_FSYNC` `IORING_FSYNC_DATASYNC`, and `IOSQE_IO_LINK` op chaining) with automatic,
transparent fallback to `std/fs/direct` (`pwrite`/`pwritev2`/`pread`/`fdatasync`) on macOS,
Windows, and restricted Linux seccomp kernels.

Designed to register 4 KB-aligned `std/fs/log_arena` DMA slabs once and submit batches of
positional writes plus a linked `fdatasync` in a single kernel transition.

## Constants
- `OP_WRITE_FIXED = 1`
- `OP_READ_FIXED = 2`
- `OP_WRITE = 3`
- `OP_READ = 4`
- `OP_FDATASYNC = 5`
- `OP_NOP = 6`
- `FLAG_NONE = 0`
- `FLAG_LINK = 1`
- `DESC_WORDS = 8`
- `MAX_RING_ENTRIES = 256`

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 12 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Prefer `std/fs/batch` (`read_files_batch`, `read_ranges_batch`, `write_ranges_batch`) for multi-file or multi-range batched I/O; drop down to `std/fs/io_uring` only when registering persistent 4 KB-aligned `std/fs/log_arena` DMA slabs across many batches.

## Invariants
- `IoRing`: `1 <= entries <= 256 and 0 <= reg_count <= 2`
- `IoBatch`: `1 <= cap <= 256 and 0 <= count <= cap and len(ops) == cap * 8`

## Behavior

### `clamp_entries(entries: int) -> int`

Clamps requested ring/batch capacity into `[1, 256]`.

- Returns `1 <= result <= 256`

| entries | returns |
| --- | --- |
| -4 | 1 |
| 0 | 1 |
| 1 | 1 |
| 32 | 32 |
| 256 | 256 |
| 1024 | 256 |

### `batch_new(max_ops: int) -> IoBatch`

Allocates an empty `IoBatch` holding up to `clamp_entries(max_ops)` 8-word (`64`-byte) submission
descriptors.

### `batch_reset(b: IoBatch) -> unit`

Clears `b.count` back to `0` so the pre-allocated descriptor buffer can be reused with zero
allocations.

### `batch_len(b: IoBatch) -> int`

Returns the number of queued operations in `b` (`0 <= result <= b.cap`).

- Returns `0 <= result <= 256`

### `batch_push_write_fixed(b: IoBatch, fd: int, file_off: int, buf_idx: int, buf_off: int, length: int, link: bool) -> bool`

Queues an `IORING_OP_WRITE_FIXED` descriptor targeting registered DMA buffer `buf_idx` (`0` or
`1`) slice `[buf_off .. buf_off + length]` at explicit file offset `file_off >= 0`. Sets
`IOSQE_IO_LINK` when `link` is `true`. Returns `false` if full or invalid arguments.

### `batch_push_read_fixed(b: IoBatch, fd: int, file_off: int, buf_idx: int, buf_off: int, length: int, link: bool) -> bool`

Queues an `IORING_OP_READ_FIXED` descriptor reading `length` bytes from `file_off >= 0` directly
into registered DMA buffer `buf_idx` (`0` or `1`) at `buf_off`.

### `batch_push_write(b: IoBatch, fd: int, file_off: int, buf_off: int, length: int, link: bool) -> bool`

Queues an unregistered `IORING_OP_WRITE` descriptor writing `data_buf[buf_off .. buf_off + length]`
at explicit `file_off >= 0`.

### `batch_push_read(b: IoBatch, fd: int, file_off: int, buf_off: int, length: int, link: bool) -> bool`

Queues an unregistered `IORING_OP_READ` descriptor reading `length` bytes from `file_off >= 0`
into `data_buf[buf_off .. buf_off + length]`.

### `batch_push_fdatasync(b: IoBatch, fd: int, link: bool) -> bool`

Queues an `IORING_OP_FSYNC` (`IORING_FSYNC_DATASYNC`) descriptor on `fd`.

### `batch_push_nop(b: IoBatch, link: bool) -> bool`

Queues an `IORING_OP_NOP` probe descriptor (completes with `0`).

### `batch_result_at(b: IoBatch, idx: int) -> int`

Returns the signed completion result (`>= 0` bytes transferred / `0` for `FDATASYNC`/`NOP`, or
negative `-errno` / `-1` on error) for operation `idx` after `ring_submit_batch`.

### `ring_open(entries: int) -> IoRing`

Initializes a Linux `io_uring` instance with `clamp_entries(entries)` SQ slots via
`fs.uring_setup`. If the host OS or seccomp policy does not support `io_uring`, returns a live
fallback `IoRing` (`using_uring == false`) backed transparently by `std/fs/direct`.

### `ring_open_fallback(entries: int) -> IoRing`

Constructs an `IoRing` explicitly using the portable `std/fs/direct` fallback path (useful for
deterministic cross-path testing on Linux).

### `ring_is_kernel_uring(r: IoRing) -> bool`

Returns `true` iff `r` is backed by a live Linux kernel `io_uring` instance.

### `ring_register_bufs(r: IoRing, b0: bytes, b1: bytes) -> int`

Registers one (`len(b1) == 0`) or two (`len(b0) > 0 and len(b1) > 0`) pre-allocated DMA buffers
with the kernel via `IORING_REGISTER_BUFFERS` (or retains them for fallback `WRITE_FIXED` /
`READ_FIXED` execution). Passing empty `b0` unregisters any previously registered buffers.
Returns the number of registered buffers (`0..=2`).

- Returns `0 <= result <= 2`

### `ring_submit_kernel(r: IoRing, b: IoBatch, data_buf: bytes) -> int`

Submits all queued operations in `b` directly to a live Linux kernel `io_uring` instance in a
single `io_uring_enter` syscall without pulling in the portable `std/fs/direct` fallback path.
Returns `0` if `b` is empty, the number of completed operations (`>= 0`) on success, or `-1` if
`r` is not backed by a kernel `io_uring` or submission fails.

- Returns `result >= -1 and (b.count == 0 implies result == 0) and ((b.count > 0 and not r.using_uring) implies result == -1)`

### `ring_submit_batch(r: IoRing, b: IoBatch, data_buf: bytes) -> int`

Submits all queued operations in `b` and waits for all completions, writing each CQE result into
`b.ops[i * 8 + 7]`. On Linux `io_uring`, submits the entire batch in a single `io_uring_enter`
syscall; on fallback rings, executes each descriptor via `std/fs/direct` (coalescing adjacent
contiguous writes via `pwritev2` and honoring `FLAG_LINK` cancellation). Returns the number of
completed operations (`0..=b.count`) or `-1` on fatal submission error.

- Returns `result >= -1`

### `ring_close(r: IoRing) -> bool`

Unregisters any fixed buffers, unmaps the kernel SQ/CQ/SQE rings, and closes the `io_uring` fd
(or resets a fallback ring). Safe to call more than once.
