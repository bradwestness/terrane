# ext/sqlite

Embedded SQLite 3.55.0 extension plate backed by a minimal WASI Preview 1 `sqlite3.wasm` compiled
ahead-of-time via `## Wasm` streaming native codegen. Provides safe, parameterized SQL queries,
typed row iteration, JSON query output, and capability-sandboxed file-backed persistence (`fs_root`)
with zero external `.so`/`.dll` dependencies.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `ext/sql` (allow: `alloc`)

## Wasm
- `sqlite3` <- `wasm/sqlite3.wasm` (blake3: `c94142a766b2439c4488f7292e5644bd9440ec29b21990914223a9ea7175c18b`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked
