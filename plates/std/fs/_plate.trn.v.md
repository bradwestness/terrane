# std/fs

Virtualized capability-confined filesystem plate (`file` read/write/rename/write_atomic/copy/delete/append primitives over deterministic `SimFs` with zero ambient OS disk access).

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
