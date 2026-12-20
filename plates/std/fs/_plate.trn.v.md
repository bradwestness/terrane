# std/fs

Virtualized capability-confined filesystem plate (`file` read/write/rename/write_atomic/copy/delete/append primitives over deterministic `SimFs` and native OS files) plus Z3-verified 4 KB-aligned lock-free storage arena codecs (`log_arena`).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
