# std/fs

Virtualized capability-confined filesystem plate (`file` read/write/rename/write_atomic/copy/delete/append primitives over deterministic `SimFs` and native OS files), Z3-verified 4 KB-aligned lock-free storage arena codecs (`log_arena`), native direct positional/vectored I/O handles (`direct`), raw-syscall Linux `io_uring` registered-buffer batched I/O with automatic `pwritev` fallback (`io_uring`), and high-level batched multi-file / multi-range `io_uring` helpers (`batch`).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
